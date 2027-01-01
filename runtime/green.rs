// Green threads in a built program: the order is tasks.rs, as in the VM; here
// each task's stack, and what the program keeps in globals, is put away and
// brought back.
use crate::context::Context;
use crate::heap;
use crate::tasks::{Tasks, Why, DEADLOCK};
use std::cell::RefCell;
use std::sync::atomic::Ordering;

// A built program keeps its call stack, error state and GC roots in global
// variables. Each task needs its own, so they are copied out when a task is
// left and copied back when it runs again:
//   depth, ids, lines, selves  the calls now running (for error reports)
//   error                      the error being thrown, if any
//   at                         the line now running
//   roots                      newest frame of references (for the collector)
//   thrown, held               where the error was thrown from
// What the program's globals held when a task was left
#[derive(Default)]
struct Kept {
    depth: i64,
    ids: Vec<i32>,
    lines: Vec<i64>,
    selves: Vec<usize>,
    error: usize,
    at: i64,
    roots: usize,
    thrown: (i64, String),
    held: Vec<(i64, String)>,
    floor: usize, // The lowest address for calls on the task's own stack
}

// "context" is the task's own machine stack (see context.rs).
struct Task {
    main: bool,
    context: Option<Box<Context>>,
    closure: *mut heap::Header, // What it runs; null for the script
    kept: Kept,
}

// Everything about the tasks of this program.
#[derive(Default)]
struct State {
    tasks: Tasks<Box<Task>>,
    running: Option<Box<Task>>,
    ended: Option<Box<Task>>, // Its stack goes once another one runs
    selves: usize,            // Where the program keeps these globals
    error: usize,
    roots: usize,
    oldest: usize, // The roots every task starts with: the statics
}

// Never dropped: when the program ends from inside a task, the stack it is
// running on must stay
thread_local!(static STATE: &'static RefCell<State> = Box::leak(Box::default()));

// The only door to the state. Keep the borrow short: switching to another task
// while it is borrowed would make that task's borrow fail.
// Nothing that could collect, or switch, is done while this is borrowed
fn state<T>(use_it: impl FnOnce(&mut State) -> T) -> T {
    STATE.with(|state| use_it(&mut state.borrow_mut()))
}

// Called once at the start of the program. The compiled code gives the
// addresses of its globals, so that this file can swap them.
#[no_mangle]
pub extern "C" fn nawa_rt_tasks(
    selves: *mut usize, error: *mut usize, roots: *mut usize, oldest: usize,
) {
    crate::callback::owner();
    state(|s| {
        s.selves = selves as usize;
        s.error = error as usize;
        s.roots = roots as usize;
        s.oldest = oldest;
    });
}

// The globals that are the program's, read and written
unsafe fn globals() -> (*mut i64, *mut i32, *mut i64, *mut i64) {
    (
        crate::DEPTH.load(Ordering::Relaxed),
        crate::IDS.load(Ordering::Relaxed),
        crate::LINES.load(Ordering::Relaxed),
        crate::AT.load(Ordering::Relaxed),
    )
}

// Copies the globals out. Only the part of the arrays in use ("depth" items).
fn keep(s: &State) -> Kept {
    unsafe {
        let (depth, ids, lines, at) = globals();
        let used = (*depth).max(0) as usize;
        Kept {
            depth: *depth,
            ids: std::slice::from_raw_parts(ids, used).to_vec(),
            lines: std::slice::from_raw_parts(lines, used).to_vec(),
            selves: std::slice::from_raw_parts(s.selves as *const usize, used).to_vec(),
            error: *(s.error as *const usize),
            at: *at,
            roots: *(s.roots as *const usize),
            thrown: crate::lock(&crate::THROWN).clone(),
            held: crate::lock(&crate::HELD).clone(),
            floor: *crate::FLOOR.load(Ordering::Relaxed),
        }
    }
}

fn bring_back(s: &State, kept: &Kept) {
    unsafe {
        let (depth, ids, lines, at) = globals();
        *depth = kept.depth;
        std::ptr::copy_nonoverlapping(kept.ids.as_ptr(), ids, kept.ids.len());
        std::ptr::copy_nonoverlapping(kept.lines.as_ptr(), lines, kept.lines.len());
        let selves = s.selves as *mut usize;
        std::ptr::copy_nonoverlapping(kept.selves.as_ptr(), selves, kept.selves.len());
        *(s.error as *mut usize) = kept.error;
        *at = kept.at;
        *crate::FLOOR.load(Ordering::Relaxed) = kept.floor;
        *(s.roots as *mut usize) = kept.roots;
    }
    *crate::lock(&crate::THROWN) = kept.thrown.clone();
    *crate::lock(&crate::HELD) = kept.held.clone();
}

// The script is not a task until there is a second one; then it gets a record.
// The script itself, known as a task once there is a second one
fn running(s: &mut State) -> Box<Task> {
    s.running.take().unwrap_or_else(|| {
        let context = Context::main();
        Box::new(Task { main: true, context, closure: std::ptr::null_mut(), kept: Kept::default() })
    })
}

// Leaves the running task and continues another. The order of the steps is
// important:
//   1. save the globals of the current task
//   2. ask tasks.rs for the next one, and bring its globals back
//   3. release the state, and only then change the stack
// "Context::switch" returns when someone switches back to us, maybe much
// later.
// Puts the running task away and runs the next one
fn switch(why: Why, line: i64) {
    // C's frames are on the stack of a callback: no other task may run now
    if crate::callback::inside() {
        crate::fail(line, "a C callback cannot wait: another task would run in the middle of a C call");
    }
    let _ = std::io::Write::flush(&mut std::io::stdout());
    let done = matches!(why, Why::Done);
    let switched = state(|s| {
        let mut current = running(s);
        current.kept = keep(s);
        current.kept.at = line;
        let from: *mut Context = match current.context.as_deref_mut() {
            Some(context) => context,
            None => return Err("'spawn' is not supported on this system"),
        };
        let given = if done {
            s.ended = Some(current);
            None
        } else {
            Some(current)
        };
        let mut next = s.tasks.switch(given, why)?.ok_or("internal error: no task to run")?;
        bring_back(s, &next.kept);
        let to: *mut Context = next.context.as_deref_mut().ok_or("internal error: no stack")?;
        s.running = Some(next);
        Ok((from, to))
    });
    match switched {
        Ok((from, to)) => {
            if from != to {
                unsafe { Context::switch(from, to) };
            }
            drop(state(|s| s.ended.take()));
        }
        Err(message) if message == DEADLOCK => stuck(),
        Err(message) => crate::fail(line, message),
    }
}

// The innermost line of the program's own that a task is at
fn user_line(kept: &Kept) -> Option<i64> {
    let outer = kept.lines.iter().take((kept.depth - 1).max(0) as usize).rev();
    std::iter::once(&kept.at).chain(outer).copied()
        .find(|line| *line > 0 && crate::loader::users(*line as usize))
}

// Deadlock: report it at a line of the user's program, not of the library.
// Everyone waits: shows where the program's own code does
fn stuck() -> ! {
    let found = state(|s| {
        // The script, unless it has ended; then one of the tasks
        let script = s.tasks.take(|task| task.main);
        let shown = match script {
            Some(task) if user_line(&task.kept).is_some() => Some(task),
            script => {
                std::mem::forget(script);
                s.tasks.take(|task| user_line(&task.kept).is_some())
            }
        };
        shown.map(|task| {
            bring_back(s, &task.kept);
            let found = (user_line(&task.kept).unwrap_or(0), task.kept.at);
            std::mem::forget(task); // It may be the stack this runs on
            found
        })
    });
    let (shown, at) = found.unwrap_or((0, 0));
    crate::fail_at(shown, at, DEADLOCK)
}

// The first function on a new task's stack. It calls the function value given
// to "spawn", and never returns: at the end it switches away for good.
// What a new task's stack starts with
fn run() {
    drop(state(|s| s.ended.take()));
    let closure = state(|s| s.running.as_ref().map_or(std::ptr::null_mut(), |task| task.closure));
    // Its code and number, as a call of a function value reads them
    let code = crate::nawa_rt_word(closure, 0) as usize;
    let id = crate::nawa_rt_word(closure, 1) as i32;
    unsafe {
        let (depth, ids, _, _) = globals();
        // The first call, which reports leave out as they do the script
        *ids = id;
        *depth = 1;
        // This stack starts here
        *crate::FLOOR.load(Ordering::Relaxed) =
            crate::floor_of(crate::context::STACK, crate::SPARE / 2);
        let code: extern "C" fn(*mut heap::Header) = std::mem::transmute(code);
        code(closure);
        let error = *(state(|s| s.error) as *const *const heap::Header);
        if !error.is_null() {
            crate::nawa_rt_uncaught(error);
        }
    }
    switch(Why::Done, 0);
}

#[no_mangle]
pub extern "C" fn nawa_rt_task_start(closure: *mut heap::Header, line: i64) {
    // "line" is only for the report when there is no room for a stack
    let Some(context) = Context::new(run) else {
        crate::fail(line, "cannot make the stack of another task");
    };
    state(|s| {
        if s.running.is_none() {
            s.running = Some(running(s));
        }
        let kept = Kept { roots: s.oldest, ..Kept::default() };
        s.tasks.start(Box::new(Task { main: false, context: Some(context), closure, kept }));
    });
}

#[no_mangle]
pub extern "C" fn nawa_rt_task_number() -> i64 {
    state(|s| s.tasks.number())
}

#[no_mangle]
pub extern "C" fn nawa_rt_task_park(number: i64, line: i64) {
    switch(Why::Park(number), line);
}

#[no_mangle]
pub extern "C" fn nawa_rt_task_wake(number: i64) {
    state(|s| s.tasks.wake(number));
}

#[no_mangle]
pub extern "C" fn nawa_rt_task_pause(line: i64) {
    switch(Why::Pause, line);
}

/// "Time.sleep": the others run meanwhile. False when there are none
pub fn sleep(time: i64, line: i64) -> bool {
    if crate::callback::inside() {
        crate::fail(line, "a C callback cannot sleep");
    }
    let others = state(|s| s.tasks.others());
    if others {
        switch(Why::Sleep(time), line);
    }
    others
}

/// The script has ended: the program goes on until every task has
#[no_mangle]
pub extern "C" fn nawa_rt_tasks_finish() {
    if state(|s| s.tasks.others()) {
        switch(Why::WaitAll, 0);
    }
}

// The garbage collector must not free what a waiting task still uses, so it
// asks here for the references of every task that is not running.
/// What the tasks that are not running still use, for the collector
pub fn roots(found: &mut Vec<*mut heap::Header>) {
    state(|s| {
        for task in s.tasks.waiting().chain(s.running.iter()) {
            found.push(task.closure);
            found.push(task.kept.error as *mut heap::Header);
        }
        for task in s.tasks.waiting() {
            heap::frames(task.kept.roots as *const heap::Frame, found);
        }
    });
}
