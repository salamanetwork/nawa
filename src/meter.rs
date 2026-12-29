// Counts the bytes the program holds, so that running out of memory is an error
// with a line and not a crash. Shared by "nawa" and the runtime of built programs.
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

/// Without "Memory.limit" or NAWA_MAX_MEMORY
const DEFAULT: u64 = 4 << 30;

static USED: AtomicU64 = AtomicU64::new(0);
static LIMIT: AtomicU64 = AtomicU64::new(DEFAULT);
static OVER: AtomicBool = AtomicBool::new(false);

// An allocation never fails here; it raises a flag that the VM looks at between instructions
pub fn took(bytes: usize) {
    if USED.fetch_add(bytes as u64, Relaxed) + bytes as u64 > LIMIT.load(Relaxed) {
        OVER.store(true, Relaxed);
    }
}

// Replaces the allocator of the whole process (see "global_allocator" in main.rs)
pub struct Meter;

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let made = System.alloc(layout);
        if !made.is_null() {
            took(layout.size());
        }
        made
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let made = System.alloc_zeroed(layout);
        if !made.is_null() {
            took(layout.size());
        }
        made
    }

    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        USED.fetch_sub(layout.size() as u64, Relaxed);
        System.dealloc(at, layout)
    }

    unsafe fn realloc(&self, at: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let made = System.realloc(at, layout, size);
        if !made.is_null() {
            USED.fetch_sub(layout.size() as u64, Relaxed);
            took(size);
        }
        made
    }
}

/// Bytes given back that the allocator above did not see (runtime/native.rs)
#[allow(dead_code)]
pub fn gave_back(bytes: usize) {
    USED.fetch_sub(bytes as u64, Relaxed);
}

/// Reads NAWA_MAX_MEMORY: a number of bytes, 0 for no limit
pub fn start() {
    let given = std::env::var("NAWA_MAX_MEMORY").ok().and_then(|v| v.trim().parse().ok());
    if let Some(bytes) = given {
        set_limit(bytes);
    }
}

pub fn used() -> u64 {
    USED.load(Relaxed)
}

/// 0 takes the limit away
pub fn set_limit(bytes: u64) {
    LIMIT.store(if bytes == 0 { u64::MAX } else { bytes }, Relaxed);
    OVER.store(used() > LIMIT.load(Relaxed), Relaxed);
}

/// Has the limit been passed since it was last looked at?
#[inline]
pub fn over() -> bool {
    OVER.load(Relaxed)
}

/// After a collection: the error, if the program still holds too much
pub fn still_over() -> Option<String> {
    let limit = LIMIT.load(Relaxed);
    if used() > limit {
        return Some(format!("memory limit exceeded ({limit} bytes)"));
    }
    OVER.store(false, Relaxed);
    None
}

/// How much more may be taken
pub fn room() -> u64 {
    LIMIT.load(Relaxed).saturating_sub(used())
}
