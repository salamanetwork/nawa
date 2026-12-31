// Native memory: what "Memory.allocate" gives and "Memory.free" takes back.
// The collector never looks here. Every block in use is in a table, so that
// freeing what was not allocated, or twice, is an error and not damage
use crate::{fail, meter};
use std::alloc::{alloc_zeroed, dealloc, Layout};
use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

// A block in use: its bytes, its alignment, and the line that asked for it
struct Block {
    size: usize,
    align: usize,
    line: i64,
}

// By the address it starts at
static BLOCKS: Mutex<BTreeMap<usize, Block>> = Mutex::new(BTreeMap::new());

fn blocks() -> std::sync::MutexGuard<'static, BTreeMap<usize, Block>> {
    BLOCKS.lock().unwrap_or_else(|broken| broken.into_inner())
}

// "nawa build --check-memory": every read and write is looked up, freed blocks
// are kept for a while so that using them is seen, and what is left is listed
static CHECKING: AtomicBool = AtomicBool::new(false);

// Freed blocks that are still held: start -> (bytes, alignment, line of free)
struct Freed {
    blocks: BTreeMap<usize, (usize, usize, i64)>,
    order: VecDeque<usize>,
    bytes: usize,
}

static FREED: Mutex<Freed> =
    Mutex::new(Freed { blocks: BTreeMap::new(), order: VecDeque::new(), bytes: 0 });
const KEPT: usize = 16 << 20;

fn freed() -> std::sync::MutexGuard<'static, Freed> {
    FREED.lock().unwrap_or_else(|broken| broken.into_inner())
}

fn checking() -> bool {
    CHECKING.load(Ordering::Relaxed)
}

/// After an error the program stops: no list of what was left
pub fn stop_checking() {
    CHECKING.store(false, Ordering::Relaxed);
}

#[no_mangle]
pub extern "C" fn nawa_rt_native_checking() {
    CHECKING.store(true, Ordering::Relaxed);
}

#[no_mangle]
pub extern "C" fn nawa_rt_native_allocate(count: i64, size: i64, align: i64, line: i64) -> i64 {
    if count < 0 {
        fail(line, &format!("cannot allocate {count} elements"));
    }
    // Not even a block of no elements is at address 0
    let bytes = count.checked_mul(size).and_then(|b| usize::try_from(b.max(1)).ok());
    let layout = bytes.and_then(|b| Layout::from_size_align(b, align as usize).ok());
    let Some(layout) = layout else {
        fail(line, &format!("cannot allocate {count} elements of {size} bytes: too large"));
    };
    let at = unsafe { alloc_zeroed(layout) };
    if at.is_null() {
        fail(line, "out of memory");
    }
    // The program's own allocator does not see this one (see meter.rs)
    meter::took(layout.size());
    if meter::over() {
        crate::heap::collect_now();
        if let Some(message) = meter::still_over() {
            fail(line, &message);
        }
    }
    let site = if checking() { crate::users_line(line) } else { 0 };
    blocks().insert(at as usize, Block { size: layout.size(), align: layout.align(), line: site });
    at as i64
}

#[no_mangle]
pub extern "C" fn nawa_rt_native_free(address: i64, line: i64) {
    let start = address as usize;
    let Some(block) = blocks().remove(&start) else {
        let before = freed().blocks.get(&start).map(|&(_, _, at)| at);
        if let Some(at) = before {
            fail(line, &format!("double free: this memory was freed at {}", crate::place(at)));
        }
        fail(line, "freeing memory that is not allocated: freed already, or not the start of a block");
    };
    meter::gave_back(block.size);
    if !checking() {
        unsafe { release(start, block.size, block.align) };
        return;
    }
    // Spoilt, and held back until many more bytes were freed
    unsafe { std::ptr::write_bytes(start as *mut u8, 0xDD, block.size) };
    let site = crate::users_line(line);
    let mut held = freed();
    held.blocks.insert(start, (block.size, block.align, site));
    held.order.push_back(start);
    held.bytes += block.size;
    while held.bytes > KEPT {
        let Some(oldest) = held.order.pop_front() else { break };
        if let Some((size, align, _)) = held.blocks.remove(&oldest) {
            held.bytes -= size;
            unsafe { release(oldest, size, align) };
        }
    }
}

unsafe fn release(start: usize, size: usize, align: usize) {
    dealloc(start as *mut u8, Layout::from_size_align_unchecked(size, align));
}

// Before a read or a write, when checking
#[no_mangle]
pub extern "C" fn nawa_rt_native_check(address: i64, bytes: i64, line: i64) {
    let (start, bytes) = (address as usize, bytes as usize);
    if bytes == 0 {
        return;
    }
    let end = start.saturating_add(bytes);
    let inside = blocks().range(..=start).next_back()
        .map_or(false, |(&at, block)| end <= at + block.size);
    if inside {
        return;
    }
    let freed_at = freed().blocks.range(..=start).next_back()
        .filter(|(&at, &(size, _, _))| start < at + size)
        .map(|(_, &(_, _, line))| line);
    if let Some(at) = freed_at {
        fail(line, &format!("use after free: this memory was freed at {}", crate::place(at)));
    }
    fail(line, &format!(
        "{bytes} bytes at this address are not inside allocated memory (memory that C owns is read through FFI.slice)"));
}

// What NAWA knows of an address, asked before memory is read that may be C's.
// "Unknown" is everything else: nothing can be checked there
pub enum Known {
    Unknown,
    Live(usize, usize),  // A block of Memory.allocate: start, bytes
    Owned(usize, usize), // The items of an owned buffer: start, bytes
    Freed(i64),          // Held after free, under "--check-memory"
}

// Set by a program that reads foreign memory: owned buffers are listed too
static TRACKING: AtomicBool = AtomicBool::new(false);
static OWNED_RANGES: Mutex<BTreeMap<usize, usize>> = Mutex::new(BTreeMap::new());

fn owned_ranges() -> std::sync::MutexGuard<'static, BTreeMap<usize, usize>> {
    OWNED_RANGES.lock().unwrap_or_else(|broken| broken.into_inner())
}

#[no_mangle]
pub extern "C" fn nawa_rt_native_tracking() {
    TRACKING.store(true, Ordering::Relaxed);
}

pub fn owned_made(start: usize, bytes: usize) {
    if TRACKING.load(Ordering::Relaxed) && bytes > 0 {
        owned_ranges().insert(start, bytes);
    }
}

pub fn owned_gone(start: usize) {
    if TRACKING.load(Ordering::Relaxed) {
        owned_ranges().remove(&start);
    }
}

// Under "--check-memory" the items of a released buffer are held for a while,
// as freed blocks are, so that reading them through foreign access is seen
static OWNED_HELD: Mutex<(VecDeque<(usize, Vec<u64>)>, usize)> = Mutex::new((VecDeque::new(), 0));

pub fn owned_hold(storage: Vec<u64>, line: i64) {
    let (start, bytes) = (storage.as_ptr() as usize, storage.capacity() * 8);
    if !TRACKING.load(Ordering::Relaxed) || !checking() || bytes == 0 {
        return;
    }
    owned_ranges().remove(&start);
    let mut held = OWNED_HELD.lock().unwrap_or_else(|broken| broken.into_inner());
    let mut ranges = freed();
    ranges.blocks.insert(start, (bytes, 0, line));
    held.0.push_back((start, storage));
    held.1 += bytes;
    while held.1 > KEPT {
        let Some((oldest, storage)) = held.0.pop_front() else { break };
        held.1 -= storage.capacity() * 8;
        ranges.blocks.remove(&oldest);
    }
}

// The block of one table that holds "start"
fn holding(map: &BTreeMap<usize, usize>, start: usize) -> Option<(usize, usize)> {
    let (&at, &size) = map.range(..=start).next_back()?;
    (start < at + size).then_some((at, size))
}

pub fn known(start: usize) -> Known {
    if let Some((&at, block)) = blocks().range(..=start).next_back() {
        if start < at + block.size {
            return Known::Live(at, block.size);
        }
    }
    if let Some((at, size)) = holding(&owned_ranges(), start) {
        return Known::Owned(at, size);
    }
    if let Some((&at, &(size, _, line))) = freed().blocks.range(..=start).next_back() {
        if start < at + size {
            return Known::Freed(line);
        }
    }
    Known::Unknown
}

// Where the next memory NAWA knows begins, after "start"
pub fn next_known(start: usize) -> usize {
    let after = (std::ops::Bound::Excluded(start), std::ops::Bound::Unbounded);
    let live = blocks().range(after).next().map(|(&at, _)| at);
    let owned = owned_ranges().range(after).next().map(|(&at, _)| at);
    let freed = freed().blocks.range(after).next().map(|(&at, _)| at);
    [live, owned, freed].into_iter().flatten().min().unwrap_or(usize::MAX)
}

/// Before the runtime reads "bytes" at "start" for Nawa.FFI: inside a block of
/// Memory.allocate the whole range must be inside it; an owned buffer is never
/// read this way; elsewhere the range must not run into memory NAWA knows
pub fn readable(start: usize, bytes: usize, line: i64) {
    if let Some(what) = unreadable(start, bytes) {
        fail(line, &what);
    }
}

fn unreadable(start: usize, bytes: usize) -> Option<String> {
    if bytes == 0 {
        return None;
    }
    let Some(end) = start.checked_add(bytes) else {
        return Some("this range runs past the end of memory".to_string());
    };
    match known(start) {
        Known::Live(at, size) => (end > at + size)
            .then(|| format!("{bytes} bytes at this address run past the end of their block")),
        // C is given the address of a buffer for one call only: a pointer to
        // one that comes back later is not a way to read it
        Known::Owned(..) => Some(OWNED_READ.to_string()),
        Known::Freed(at) => Some(format!("use after free: this memory was freed at {}", crate::place(at))),
        Known::Unknown => (end > next_known(start))
            .then(|| "this range runs from foreign memory into memory of NAWA".to_string()),
    }
}

const OWNED_READ: &str = "this is the memory of an owned buffer: C has its address for one call only";

// A range given as foreign must not touch memory NAWA knows: that memory has
// its own slices, with their checks, and only its owner may free it. A range
// of no bytes touches nothing, but it may not start inside such memory: its
// pointer would be a pointer to it. One past the end of a block is outside
fn refused(start: usize, bytes: usize) -> Option<String> {
    Some(match known(start) {
        Known::Live(..) => "this is memory of Memory.allocate: use its Slice, not FFI.slice".to_string(),
        Known::Owned(..) => "this is the memory of an owned buffer: it cannot be a foreign slice".to_string(),
        Known::Freed(at) => format!("use after free: this memory was freed at {}", crate::place(at)),
        Known::Unknown if start.checked_add(bytes).map_or(true, |end| end > next_known(start)) => {
            "this foreign range runs into memory of NAWA".to_string()
        }
        Known::Unknown => return None,
    })
}

fn foreign(start: usize, bytes: usize, line: i64) {
    if let Some(what) = refused(start, bytes) {
        fail(line, &what);
    }
}

/// "FFI.slice of T(pointer, length)". What can be checked: the arithmetic, the
/// alignment and what NAWA itself knows. The real size and life of foreign
/// memory are the program's word
#[no_mangle]
pub extern "C" fn nawa_rt_native_foreign_slice(address: i64, count: i64, size: i64, align: i64, line: i64) {
    if count < 0 {
        fail(line, &format!("a foreign slice cannot have {count} elements"));
    }
    let start = address as u64 as usize;
    let bytes = count.checked_mul(size).and_then(|b| usize::try_from(b).ok()).filter(|&b| b <= isize::MAX as usize);
    let Some(bytes) = bytes else {
        fail(line, &format!("a foreign slice of {count} elements of {size} bytes is too large"));
    };
    if start.checked_add(bytes).is_none() {
        fail(line, "this range runs past the end of memory");
    }
    if start % align as usize != 0 {
        fail(line, &format!("this address is not a multiple of {align}, as the type needs"));
    }
    foreign(start, bytes, line);
}

// "f.pointer()" and "f.at(i)", always: the address becomes an ordinary
// pointer, which could be given to Memory.free. NAWA may have taken it for
// itself since the slice was made. (Arithmetic on that pointer afterwards is
// the program's business: a pointer does not carry where it came from)
#[no_mangle]
pub extern "C" fn nawa_rt_native_foreign_pointer(address: i64, line: i64) {
    if let Some(what) = refused(address as u64 as usize, 0) {
        fail(line, &format!("the address of this ForeignSlice is not foreign memory any more: {what}"));
    }
}

// Before a foreign read or write, when checking: NAWA may have taken the
// address for itself since the slice was made
#[no_mangle]
pub extern "C" fn nawa_rt_native_foreign_check(address: i64, bytes: i64, line: i64) {
    foreign(address as u64 as usize, bytes as usize, line);
}

/// Called when the program ends well: what was allocated and never freed
pub fn report_leaks() {
    if !checking() {
        return;
    }
    let owned = crate::owned::live();
    if owned > 0 {
        eprintln!("memory leak: {owned} owned buffers were never released");
    }
    let left = blocks();
    if left.is_empty() {
        return;
    }
    // By the place that allocated them: (blocks, bytes)
    let mut places: BTreeMap<i64, (usize, usize)> = BTreeMap::new();
    for block in left.values() {
        let one = places.entry(block.line).or_default();
        one.0 += 1;
        one.1 += block.size;
    }
    let bytes: usize = left.values().map(|b| b.size).sum();
    eprintln!("memory leak: {bytes} bytes in {} blocks were never freed", left.len());
    for (line, (count, size)) in places {
        eprintln!("  {size} bytes in {count} blocks, allocated at {}", crate::place(line));
    }
}

#[no_mangle]
pub extern "C" fn nawa_rt_native_copy(to: i64, from: i64, bytes: i64) {
    unsafe { std::ptr::copy(from as *const u8, to as *mut u8, bytes as usize) }
}

#[no_mangle]
pub extern "C" fn nawa_rt_native_outside(at: i64, length: i64, line: i64) {
    fail(line, &format!("index {at} is outside a slice of {length}"));
}

#[no_mangle]
pub extern "C" fn nawa_rt_native_slice(from: i64, to: i64, length: i64, line: i64) {
    fail(line, &format!("{from} to {to} is outside a slice of {length}"));
}

#[no_mangle]
pub extern "C" fn nawa_rt_native_aligned(address: i64, align: i64, line: i64) {
    if address % align != 0 {
        fail(line, &format!("this address is not a multiple of {align}, as the type needs"));
    }
}

// A Char that came from C or from native memory must be a Unicode character:
// safe code may hold no other
#[no_mangle]
pub extern "C" fn nawa_rt_native_scalar(value: u32, line: i64) {
    if char::from_u32(value).is_none() {
        fail(line, &format!("0x{value:X} is not a Unicode character (a UTF-16 code unit is a 'Word')"));
    }
}

#[no_mangle]
pub extern "C" fn nawa_rt_native_null(line: i64) {
    fail(line, "a null address where a Pointer is expected");
}

#[cfg(test)]
#[path = "native_tests.rs"]
mod tests;
