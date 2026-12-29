// Native memory: what "Memory.allocate" gives and "Memory.free" takes back.
// The collector never looks here. Every block in use is in a table, so that
// freeing what was not allocated, or twice, is an error and not damage
use crate::{fail, meter};
use std::alloc::{alloc_zeroed, dealloc, Layout};
use std::collections::BTreeMap;
use std::sync::Mutex;

// A block in use: its bytes and its alignment
struct Block {
    size: usize,
    align: usize,
}

// By the address it starts at
static BLOCKS: Mutex<BTreeMap<usize, Block>> = Mutex::new(BTreeMap::new());

fn blocks() -> std::sync::MutexGuard<'static, BTreeMap<usize, Block>> {
    BLOCKS.lock().unwrap_or_else(|broken| broken.into_inner())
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
    blocks().insert(at as usize, Block { size: layout.size(), align: layout.align() });
    at as i64
}

#[no_mangle]
pub extern "C" fn nawa_rt_native_free(address: i64, line: i64) {
    let start = address as usize;
    let Some(block) = blocks().remove(&start) else {
        fail(line, "freeing memory that is not allocated: freed already, or not the start of a block");
    };
    meter::gave_back(block.size);
    unsafe { dealloc(start as *mut u8, Layout::from_size_align_unchecked(block.size, block.align)) };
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

#[no_mangle]
pub extern "C" fn nawa_rt_native_null(line: i64) {
    fail(line, "a null address where a Pointer is expected");
}
