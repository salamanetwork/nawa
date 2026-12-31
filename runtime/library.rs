// A library that C calls: who may call, when, and on which thread
// (docs/en/EXPORTS-RFC.md). A program built to run by itself never comes here.
//
// Calls that are not allowed are answered without looking at anything that
// belongs to the owner thread: init and shutdown give a code, and a call of an
// export ends the process, as its signature has no room for a code.
use std::cell::Cell;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};

pub const OK: i32 = 0;
pub const ALREADY_INITIALIZED: i32 = 1;
pub const NOT_INITIALIZED: i32 = -1;
pub const WRONG_THREAD: i32 = -2;
pub const REENTRANT: i32 = -3;
pub const SHUT_DOWN: i32 = -4;
pub const NO_STACK: i32 = -5;
/// For the generated "init" only: go on and start
const PROCEED: i32 = 100;

// The state, and in the bits above it the thread that owns the library. They
// change together, in one step, so no thread ever waits for another
const UNINITIALIZED: u64 = 0;
const INITIALIZING: u64 = 1;
const READY: u64 = 2;
const ACTIVE: u64 = 3;
const SHUTTING_DOWN: u64 = 4;
const SHUT: u64 = 5;
static STATE: AtomicU64 = AtomicU64::new(UNINITIALIZED);

/// Is this process running a library? Then some things the runtime does for a
/// program of its own are not done
static LIBRARY: AtomicBool = AtomicBool::new(false);

pub fn is_library() -> bool {
    LIBRARY.load(SeqCst)
}

// A number for each thread that is never given twice: the system may give a new
// thread the identifier of one that ended, and it must not become the owner
fn this_thread() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    thread_local!(static MINE: Cell<u64> = const { Cell::new(0) });
    MINE.with(|mine| {
        if mine.get() == 0 {
            mine.set(NEXT.fetch_add(1, SeqCst));
        }
        mine.get()
    })
}

fn word(state: u64, owner: u64) -> u64 {
    owner << 8 | state
}

// The lowest address a NAWA call may be made from on the owner's stack
static FLOOR: AtomicU64 = AtomicU64::new(0);

pub fn floor() -> usize {
    FLOOR.load(SeqCst) as usize
}

// What init answers, and takes the library when it may
fn begin() -> i32 {
    let me = this_thread();
    loop {
        let now = STATE.load(SeqCst);
        let (state, owner) = (now & 0xFF, now >> 8);
        return match state {
            UNINITIALIZED => {
                if STATE.compare_exchange(now, word(INITIALIZING, me), SeqCst, SeqCst).is_err() {
                    continue;
                }
                PROCEED
            }
            SHUT => SHUT_DOWN,
            _ if owner != me => WRONG_THREAD,
            READY => ALREADY_INITIALIZED,
            _ => REENTRANT,
        };
    }
}

// From "from" to "to" on this thread; or the code that says why not
fn change(from: u64, to: u64) -> Result<(), i32> {
    let me = this_thread();
    match STATE.compare_exchange(word(from, me), word(to, me), SeqCst, SeqCst) {
        Ok(_) => Ok(()),
        Err(now) => Err(match (now & 0xFF, now >> 8) {
            (UNINITIALIZED, _) => NOT_INITIALIZED,
            (SHUT, _) => SHUT_DOWN,
            (_, owner) if owner != me => WRONG_THREAD,
            _ => REENTRANT,
        }),
    }
}

// The process ends: a misused library cannot say so in a result
fn refuse(export: &str, why: &str) -> ! {
    eprintln!("nawa: fatal: call of '{export}' {why}");
    std::process::exit(1);
}

#[no_mangle]
pub extern "C" fn nawa_rt_library_begin() -> i32 {
    // The stack is looked at first: nothing is taken when it is too small
    let Some(floor) = stack_floor() else {
        return NO_STACK;
    };
    let answer = begin();
    if answer == PROCEED {
        LIBRARY.store(true, SeqCst);
        FLOOR.store(floor as u64, SeqCst);
        residency::stay();
        // Unlike "nawa_rt_start", the host's stack limit is left alone
        crate::meter::start();
    }
    answer
}

#[no_mangle]
pub extern "C" fn nawa_rt_library_ready() {
    let _ = std::io::stdout().flush();
    let _ = change(INITIALIZING, READY);
}

/// Before an export touches anything of the owner thread
///
/// # Safety
/// "name" is a text the compiler wrote into the program
#[no_mangle]
pub unsafe extern "C" fn nawa_rt_library_enter(name: *const u8, length: usize) {
    if let Err(code) = change(READY, ACTIVE) {
        let why = match code {
            NOT_INITIALIZED => "before the library's init",
            SHUT_DOWN => "after the library's shutdown",
            WRONG_THREAD => "from a thread that does not own the library",
            _ => "while the library is already running (reentry is not supported)",
        };
        refuse(crate::text(name, length), why);
    }
}

#[no_mangle]
pub extern "C" fn nawa_rt_library_leave() {
    let _ = std::io::stdout().flush();
    let _ = change(ACTIVE, READY);
}

/// # Safety
/// "name" is a text the compiler wrote into the program
#[no_mangle]
pub unsafe extern "C" fn nawa_rt_library_null(name: *const u8, length: usize, argument: i64) -> ! {
    refuse(crate::text(name, length), &format!("with NULL as argument {argument}, which may not be NULL"));
}

/// A logical end: output and the list of leaks. Memory is not all given back
#[no_mangle]
pub extern "C" fn nawa_rt_library_shutdown() -> i32 {
    if let Err(code) = change(READY, SHUTTING_DOWN) {
        return code;
    }
    crate::nawa_rt_finish();
    let _ = change(SHUTTING_DOWN, SHUT);
    OK
}

// The lowest address for calls on this thread's stack, with room left for the
// runtime below it. None when what is left of the stack is too little to start
fn stack_floor() -> Option<usize> {
    let (low, size) = stack::bounds()?;
    // A quarter of a small stack, 1 MB of a large one
    let spare = (size / 4).clamp(32 << 10, 1 << 20);
    let mark = 0u8;
    let here = std::hint::black_box(&mark) as *const u8 as usize;
    let floor = low.checked_add(spare)?;
    (here > floor.checked_add(32 << 10)?).then_some(floor)
}

#[cfg(target_os = "linux")]
mod stack {
    // pthread_attr_t of glibc on x86-64 is 56 bytes
    #[repr(C, align(8))]
    struct Attributes([u64; 8]);
    extern "C" {
        fn pthread_self() -> usize;
        fn pthread_getattr_np(thread: usize, attributes: *mut Attributes) -> i32;
        fn pthread_attr_getstack(attributes: *const Attributes, low: *mut usize, size: *mut usize) -> i32;
        fn pthread_attr_destroy(attributes: *mut Attributes) -> i32;
    }

    pub fn bounds() -> Option<(usize, usize)> {
        let mut attributes = Attributes([0; 8]);
        let (mut low, mut size) = (0, 0);
        unsafe {
            if pthread_getattr_np(pthread_self(), &mut attributes) != 0 {
                return None;
            }
            let found = pthread_attr_getstack(&attributes, &mut low, &mut size);
            pthread_attr_destroy(&mut attributes);
            (found == 0).then_some((low, size))
        }
    }
}

#[cfg(windows)]
mod stack {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentThreadStackLimits(low: *mut usize, high: *mut usize);
    }

    pub fn bounds() -> Option<(usize, usize)> {
        let (mut low, mut high) = (0, 0);
        unsafe { GetCurrentThreadStackLimits(&mut low, &mut high) };
        Some((low, high.checked_sub(low)?))
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
mod stack {
    pub fn bounds() -> Option<(usize, usize)> {
        None // Libraries are for Linux and Windows
    }
}

// The library's code must stay mapped: its thread-local state and the stacks of
// its tasks point into it. Linux is told when the library is linked
// ("-z nodelete"); Windows is asked here
mod residency {
    #[cfg(windows)]
    pub fn stay() {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetModuleHandleExW(flags: u32, address: *const u8, module: *mut usize) -> i32;
        }
        const PIN: u32 = 1;
        const FROM_ADDRESS: u32 = 4;
        static HERE: u8 = 0;
        let mut module = 0;
        if unsafe { GetModuleHandleExW(PIN | FROM_ADDRESS, &HERE, &mut module) } == 0 {
            eprintln!("nawa: fatal: the library cannot be kept in memory");
            std::process::exit(1);
        }
    }

    #[cfg(not(windows))]
    pub fn stay() {}
}

#[cfg(test)]
#[path = "library_tests.rs"]
mod tests;
