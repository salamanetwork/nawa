// Stacks of their own for the tasks, and the switch between them: fibers on
// Windows, ucontext with mmap on Linux. No outside crates.

/// How much each task can use; only what it touches takes memory
pub const STACK: usize = 16 * 1024 * 1024;

// ---- Windows: "fibers", a stack that the program switches by itself ----
#[cfg(windows)]
mod os {
    use super::STACK;
    use std::ffi::c_void;

    // Functions of Windows itself (kernel32.dll), declared by hand.
    #[link(name = "kernel32")]
    extern "system" {
        fn ConvertThreadToFiber(parameter: *mut c_void) -> *mut c_void;
        fn CreateFiberEx(
            commit: usize, reserve: usize, flags: u32,
            start: extern "system" fn(*mut c_void), parameter: *mut c_void,
        ) -> *mut c_void;
        fn SwitchToFiber(fiber: *mut c_void);
        fn DeleteFiber(fiber: *mut c_void);
    }

    pub struct Context {
        fiber: *mut c_void,
        made: bool, // By "new": the thread's own is not deleted
    }

    extern "system" fn start(run: *mut c_void) {
        let run: fn() = unsafe { std::mem::transmute(run) };
        run();
        std::process::abort(); // "run" switches away for good
    }

    impl Context {
        /// The one that is running now
        pub fn main() -> Option<Box<Context>> {
            let fiber = unsafe { ConvertThreadToFiber(std::ptr::null_mut()) };
            (!fiber.is_null()).then(|| Box::new(Context { fiber, made: false }))
        }

        pub fn new(run: fn()) -> Option<Box<Context>> {
            // Reserved, and committed only as it is used
            let fiber = unsafe { CreateFiberEx(0, STACK, 0, start, run as *mut c_void) };
            (!fiber.is_null()).then(|| Box::new(Context { fiber, made: true }))
        }

        pub unsafe fn switch(_from: *mut Context, to: *mut Context) {
            SwitchToFiber((*to).fiber);
        }
    }

    impl Drop for Context {
        fn drop(&mut self) {
            if self.made {
                unsafe { DeleteFiber(self.fiber) };
            }
        }
    }
}

// ---- Linux: "ucontext" saves and restores the registers; "mmap" asks the
// system for the memory of a stack. Memory is only used when touched, so a
// task that recurses little costs little. ----
#[cfg(all(target_os = "linux", target_env = "gnu"))]
mod os {
    use super::STACK;
    use std::ffi::{c_int, c_void};

    // "bytes" is where Linux saves the registers (the C type ucontext_t).
    // More than "ucontext_t" takes on x86_64 and aarch64, and aligned for it.
    // Only "uc_link" and "uc_stack" are touched here, at the same places on both
    #[repr(C, align(64))]
    pub struct Context {
        bytes: [u8; 8192],
        stack: *mut c_void,
    }

    extern "C" {
        fn getcontext(context: *mut c_void) -> c_int;
        fn makecontext(context: *mut c_void, start: extern "C" fn(), count: c_int, ...);
        fn swapcontext(from: *mut c_void, to: *const c_void) -> c_int;
        fn mmap(at: *mut c_void, length: usize, can: c_int, flags: c_int, file: c_int, offset: i64)
            -> *mut c_void;
        fn mprotect(at: *mut c_void, length: usize, can: c_int) -> c_int;
        fn munmap(at: *mut c_void, length: usize) -> c_int;
    }

    const READ_WRITE: c_int = 1 | 2;
    const FLAGS: c_int = 0x02 | 0x20 | 0x4000; // Private, anonymous, no reserve
    // The first 64 KB of each stack may not be read or written. A task that runs
    // past its stack is stopped there, instead of spoiling other memory.
    const GUARD: usize = 64 * 1024; // Running off the stack stops the program

    static mut RUN: fn() = || {};

    extern "C" fn start() {
        unsafe { (std::ptr::addr_of!(RUN).read())() };
        std::process::abort(); // It switches away for good
    }

    impl Context {
        fn empty() -> Box<Context> {
            Box::new(Context { bytes: [0; 8192], stack: std::ptr::null_mut() })
        }

        /// The one that is running now
        pub fn main() -> Option<Box<Context>> {
            Some(Context::empty()) // Filled in when it is left
        }

        pub fn new(run: fn()) -> Option<Box<Context>> {
            let mut made = Context::empty();
            unsafe {
                let stack = mmap(std::ptr::null_mut(), STACK, READ_WRITE, FLAGS, -1, 0);
                if stack as isize == -1 {
                    return None;
                }
                made.stack = stack;
                if mprotect(stack, GUARD, 0) != 0 {
                    return None;
                }
                let context = made.bytes.as_mut_ptr();
                if getcontext(context.cast()) != 0 {
                    return None;
                }
                let base = stack.cast::<u8>().add(GUARD);
                context.add(16).cast::<*mut u8>().write(base); // ss_sp
                context.add(32).cast::<usize>().write(STACK - GUARD); // ss_size
                std::ptr::addr_of_mut!(RUN).write(run);
                makecontext(context.cast(), start, 0);
            }
            Some(made)
        }

        pub unsafe fn switch(from: *mut Context, to: *mut Context) {
            if swapcontext((*from).bytes.as_mut_ptr().cast(), (*to).bytes.as_ptr().cast()) != 0 {
                std::process::abort();
            }
        }
    }

    impl Drop for Context {
        fn drop(&mut self) {
            if !self.stack.is_null() {
                unsafe { munmap(self.stack, STACK) };
            }
        }
    }
}

// ---- Any other system: not supported yet ----
#[cfg(not(any(windows, all(target_os = "linux", target_env = "gnu"))))]
mod os {
    // Not written for this system yet: "spawn" stops the program
    pub struct Context;

    impl Context {
        pub fn main() -> Option<Box<Context>> {
            None
        }

        pub fn new(_run: fn()) -> Option<Box<Context>> {
            None
        }

        pub unsafe fn switch(_from: *mut Context, _to: *mut Context) {}
    }
}

pub use os::Context;
