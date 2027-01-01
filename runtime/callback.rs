// NAWA functions that C calls (FFI Phase 3).
//
// C never gets the address of a NAWA function value. It gets the address of a
// small function that "nawa build" writes for each signature, and, as the
// "void*" context, a number. The number names an entry of the table here. It is
// never used twice, so a pointer that C kept and calls late meets a message and
// not memory that was freed.
//
// The table is the owner thread's own (thread_local): a call from another
// thread finds nothing and ends the process before it touches managed memory.
//
// While a callback runs, C's frames are on the stack. No other task may run
// then, so waiting inside one is an error (green.rs asks "inside").

use crate::heap;
use std::cell::{Cell, RefCell};

// The function values of one foreign call that share a context
struct Entry {
    token: i64,
    // The collector does not move objects, and the caller's frame keeps these
    // alive until the foreign call has returned
    functions: Vec<*mut heap::Header>,
}

thread_local! {
    static OPEN: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) };
    static NEXT: Cell<i64> = const { Cell::new(1) };
    static DEPTH: Cell<u32> = const { Cell::new(0) };
    // Set on the one thread that runs NAWA code
    static OWNER: Cell<bool> = const { Cell::new(false) };
}

/// The thread that calls this is the one that runs the program
pub fn owner() {
    OWNER.with(|o| o.set(true));
}

/// Is a callback on the stack?
pub fn inside() -> bool {
    DEPTH.with(Cell::get) > 0
}

// Nothing of the program may be touched here: this may be any thread
fn refuse(why: &str) -> ! {
    eprintln!("error: {why}");
    std::process::abort();
}

#[no_mangle]
pub extern "C" fn nawa_rt_callback_open() -> i64 {
    let token = NEXT.with(|n| {
        let token = n.get();
        n.set(token + 1);
        token
    });
    OPEN.with(|open| open.borrow_mut().push(Entry { token, functions: Vec::new() }));
    token
}

#[no_mangle]
pub extern "C" fn nawa_rt_callback_set(token: i64, slot: i64, function: *mut heap::Header) {
    OPEN.with(|open| {
        if let Some(entry) = open.borrow_mut().iter_mut().rev().find(|e| e.token == token) {
            let slot = slot as usize;
            if entry.functions.len() <= slot {
                entry.functions.resize(slot + 1, std::ptr::null_mut());
            }
            entry.functions[slot] = function;
        }
    });
}

#[no_mangle]
pub extern "C" fn nawa_rt_callback_close(token: i64) {
    OPEN.with(|open| {
        let mut open = open.borrow_mut();
        // Foreign calls nest, so they end in the opposite order
        if open.pop().map(|e| e.token) != Some(token) {
            refuse("internal error: callbacks closed out of order");
        }
    });
}

/// Keeps the caller's reference in use until after the foreign call
#[no_mangle]
pub extern "C" fn nawa_rt_callback_keep(_function: *mut heap::Header) {}

/// A callback with a context begins: the function value it names
#[no_mangle]
pub extern "C" fn nawa_rt_callback_enter(token: i64, slot: i64) -> *mut heap::Header {
    let found = OPEN.with(|open| {
        open.borrow().iter().rev().find(|e| e.token == token)
            .and_then(|e| e.functions.get(slot as usize).copied())
    });
    match found {
        Some(function) if !function.is_null() => {
            DEPTH.with(|d| d.set(d.get() + 1));
            function
        }
        _ => refuse(
            "C called a NAWA callback after its foreign call had returned, from another thread, \
             or with another context",
        ),
    }
}

/// A callback without a context begins
#[no_mangle]
pub extern "C" fn nawa_rt_callback_enter_free() {
    if !OWNER.with(Cell::get) {
        refuse("C called a NAWA callback from another thread");
    }
    DEPTH.with(|d| d.set(d.get() + 1));
}

#[no_mangle]
pub extern "C" fn nawa_rt_callback_leave() {
    DEPTH.with(|d| d.set(d.get().saturating_sub(1)));
}
