// vm.rs: runs the bytecode.
//
// A loop reads the next instruction of the top frame and does it. A frame is one
// call: which function, where in it (ip), and its variables (slots). Values being
// worked on are on one shared stack. A Nawa call does not call a Rust function,
// it only pushes a frame, so deep recursion cannot crash the VM and a whole task
// can be put aside and resumed.

use crate::text_ops::{self, position, slice_range};
use crate::numbers::{self, power, truncate, Unsigned};
use crate::bytecode::{Bytecode, Op, TypeTest, Value};
use crate::decimal::Decimal;
use crate::heap::{Heap, ARRAY, CLOSURE, LIST, MAP, TUPLE};
use crate::builtins::Builtin;
use crate::tasks::{Tasks, Why};
use std::collections::HashMap;
use std::io::{BufRead, Write};

fn pop(stack: &mut Vec<Value>) -> Result<Value, String> {
    stack.pop().ok_or_else(|| "internal error: empty stack".to_string())
}

// One call that has not returned yet
struct Frame {
    function: usize,
    ip: usize,
    slots: Vec<Value>,
}

fn pop_handle(stack: &mut Vec<Value>) -> Result<usize, String> {
    match pop(stack)? {
        Value::Object(handle) => Ok(handle),
        _ => Err("internal error: not an object".into()),
    }
}


// Said for bytecode that does not fit its own classes. The compiler never makes
// it; a NIR module from a file must get an error here, not crash the VM
const NO_SUCH: &str = "internal error: the object has no such member";

pub fn run(
    program: &Bytecode,
    args: &[String],
    input: &mut dyn BufRead,
    out: &mut impl Write,
) -> Result<(), String> {
    fresh(program, program.entry, args, input, out)?;
    // The same words as a built program under "--check-memory"
    let left = crate::owned::live();
    if left > 0 && std::env::var_os("NAWA_CHECK_MEMORY").is_some() {
        eprintln!("memory leak: {left} owned buffers were never released");
    }
    Ok(())
}

/// Runs one "test" block, with fresh memory
pub fn run_test(
    program: &Bytecode,
    entry: usize,
    input: &mut dyn BufRead,
    out: &mut impl Write,
) -> Result<(), String> {
    fresh(program, entry, &[], input, out)
}

// Runs from "entry" with nothing left over from before
fn fresh(
    program: &Bytecode,
    entry: usize,
    args: &[String],
    input: &mut dyn BufRead,
    out: &mut impl Write,
) -> Result<(), String> {
    let mut frames = vec![Frame { function: entry, ip: 0, slots: Vec::new() }];
    let (mut heap, mut statics) = (Heap::new(), Vec::new());
    let mark = crate::builtins::owned_mark();
    let result = execute_traced(program, &mut frames, &mut heap, &mut statics, args, input, out);
    if result.is_err() {
        crate::builtins::owned_release_since(mark);
    }
    result
}

// The REPL compiles everything typed so far each time, then skips what already
// ran; numbers may differ between compilations, so things are matched by name
/// The functions, classes and static values of a program, each with what a
/// value that uses it counts on
#[derive(Default)]
pub struct Shapes {
    pub functions: HashMap<String, String>,
    pub classes: HashMap<String, String>,
    pub statics: HashMap<String, String>,
}

/// What a REPL keeps from one input to the next
#[derive(Default)]
pub struct Session {
    heap: Heap,
    statics: Vec<Value>,
    slots: Vec<Value>, // The top-level variables
    done: usize,       // Top-level statements that have run
    // The last program's names, to find the same things in the next one
    classes: Vec<String>,
    static_names: Vec<String>,
    callables: Vec<(usize, String)>,
    shapes: Shapes,    // Only when the program came as a NIR module
}

impl Session {
    /// May `next` take over? Every value that is alive must find the function
    /// or the class it was made from, unchanged. Without this a value could
    /// quietly run other code than it was made with
    pub fn accepts(&self, next: &Shapes) -> Result<(), String> {
        let refuse = |name: &str| {
            let shown = name.split('|').next().unwrap_or(name);
            Err(format!(
                "this input would change '{shown}', which the session still uses; \
                 :reset starts over"
            ))
        };
        let (classes, functions) = self.heap.in_use();
        for index in functions {
            let Some((_, name)) = self.callables.iter().find(|(i, _)| *i == index) else {
                continue;
            };
            if next.functions.get(name) != self.shapes.functions.get(name) {
                return refuse(name);
            }
        }
        for number in classes {
            let Some(name) = self.classes.get(number) else {
                continue;
            };
            if next.classes.get(name) != self.shapes.classes.get(name) {
                return refuse(name);
            }
        }
        for name in &self.static_names {
            let now = next.statics.get(name);
            if now.is_some() && now != self.shapes.statics.get(name) {
                return refuse(name);
            }
        }
        Ok(())
    }

    /// Kept for the next "accepts"
    pub fn remember(&mut self, shapes: Shapes) {
        self.shapes = shapes;
    }

    /// Runs what `program` has beyond the programs before it
    pub fn resume(
        &mut self,
        mut program: Bytecode,
        input: &mut dyn BufRead,
        out: &mut impl Write,
    ) -> Result<(), String> {
        let (classes, callables) = (&self.classes, &self.callables);
        self.heap.renumber(
            |old| program.shapes.iter().position(|s| s.name == classes[old]).unwrap_or(old),
            |old| {
                let name = callables.iter().find(|(i, _)| *i == old).map(|(_, n)| n);
                program.callables.iter().find(|(_, n)| Some(n) == name).map_or(old, |(i, _)| *i)
            },
        );
        let mut statics = vec![Value::Nothing; program.statics.len()];
        let code = &mut program.functions[program.entry].chunk.code;
        // Jump over everything that has already happened
        for (place, (name, start, end)) in program.statics.iter().enumerate() {
            if let Some(old) = self.static_names.iter().position(|n| n == name) {
                statics[place] = self.statics.get(old).cloned().unwrap_or(Value::Nothing);
                // A static that no code sets in this program has no range
                if start < end {
                    code[*start] = Op::Jump(*end);
                }
            }
        }
        let Some(count) = program.statements.len().checked_sub(1) else {
            return Err("internal error: no statements to run".into());
        };
        let (first, next, end) = (
            program.statements[0],
            program.statements[self.done.min(count)],
            program.statements[count],
        );
        if next > first {
            code[first] = Op::Jump(next);
        }
        code.truncate(end); // No "main"
        self.statics = statics;
        self.done = count;
        self.classes = program.shapes.iter().map(|s| s.name.clone()).collect();
        self.static_names = program.statics.iter().map(|(n, _, _)| n.clone()).collect();
        self.callables = program.callables.clone();

        let slots = std::mem::take(&mut self.slots);
        let mut frames = vec![Frame { function: program.entry, ip: 0, slots }];
        let mark = crate::builtins::owned_mark();
        let result = execute_traced(
            &program, &mut frames, &mut self.heap, &mut self.statics, &[], input, out,
        );
        if let Some(script) = frames.into_iter().next() {
            self.slots = script.slots;
        }
        if result.is_err() {
            crate::builtins::owned_release_since(mark);
        }
        result
    }
}

// An error is "line N: message", then one "\u{1}name\u{1}line" for each call
// that led there, the innermost first. diagnostics.rs shows them.
fn execute_traced(
    program: &Bytecode,
    frames: &mut Vec<Frame>,
    heap: &mut Heap,
    statics: &mut Vec<Value>,
    args: &[String],
    input: &mut dyn BufRead,
    out: &mut impl Write,
) -> Result<(), String> {
    let mut line = 0;
    heap.shapes = program.shapes.clone();
    // Where an uncaught error was thrown: unwinding removes those frames
    let mut thrown: Vec<(usize, usize)> = Vec::new();
    execute(program, frames, heap, statics, args, input, out, &mut line, &mut thrown).map_err(|message| {
        let mut report = format!("line {line}: {message}");
        let calls = if thrown.is_empty() { positions(frames) } else { thrown };
        for &(index, ip) in calls.iter().rev() {
            let function = &program.functions[index];
            let at = ip.checked_sub(1).and_then(|i| function.chunk.lines.get(i));
            if let (Some(at), false) = (at, function.name == "@script" || function.name.is_empty()) {
                report.push_str(&format!("\n\u{1}{}\u{1}{at}", function.name));
            }
        }
        report
    })
}

// Function and place of every frame, for the stack trace
fn positions(frames: &[Frame]) -> Vec<(usize, usize)> {
    frames.iter().map(|f| (f.function, f.ip)).collect()
}

// Everything that belongs to one task
// A task that is not running: what the loop below keeps of the running one
struct Fiber {
    main: bool, // The script itself
    frames: Vec<Frame>,
    stack: Vec<Value>,
    handlers: Vec<(usize, usize, usize)>,
    origin: Vec<(usize, usize)>,
    thrown_at: usize,
    held: Vec<(usize, Vec<(usize, usize)>)>,
}

// The collector must also see the values of tasks that are waiting
// What the waiting tasks still use
fn roots(tasks: &Tasks<Fiber>) -> impl Iterator<Item = &Value> {
    tasks.waiting().flat_map(|fiber| {
        fiber.stack.iter().chain(fiber.frames.iter().flat_map(|f| f.slots.iter()))
    })
}

// The innermost line of the program's own that a task is at
fn user_line(program: &Bytecode, frames: &[Frame]) -> Option<usize> {
    frames.iter().rev().find_map(|frame| {
        let chunk = &program.functions[frame.function].chunk;
        if frame.ip >= chunk.code.len() {
            return None; // The script, ended
        }
        let line = *chunk.lines.get(frame.ip.checked_sub(1)?)?;
        (line / crate::loader::STRIDE < crate::loader::LIBRARY).then_some(line)
    })
}

// The loop itself
fn execute(
    program: &Bytecode,
    frames: &mut Vec<Frame>,
    heap: &mut Heap,
    statics: &mut Vec<Value>,
    args: &[String],
    input: &mut dyn BufRead,
    out: &mut impl Write,
    line: &mut usize,
    thrown: &mut Vec<(usize, usize)>,
) -> Result<(), String> {
    let mut tasks = Tasks::default();
    let mut main = true;
    let result = (|| -> Result<(), String> {
    // State for errors: where thrown, and the open "try" blocks
    let mut origin = Vec::new(); // The calls at the last "throw"
    let mut stack: Vec<Value> = Vec::new();
    // Open "try" blocks: frames, stack size and where to continue
    let mut handlers: Vec<(usize, usize, usize)> = Vec::new();
    let mut thrown_at = 0;
    let mut held = Vec::new(); // Traces kept while deferred code runs

    // Puts the running task away and takes the next. Nothing is left when
    // this gives "false"
    macro_rules! switch {
        ($current:expr, $why:expr) => {{
            let current: bool = $current;
            let current = current.then(|| Fiber {
                main,
                frames: std::mem::take(frames),
                stack: std::mem::take(&mut stack),
                handlers: std::mem::take(&mut handlers),
                origin: std::mem::take(&mut origin),
                thrown_at,
                held: std::mem::take(&mut held),
            });
            match tasks.switch(current, $why)? {
                Some(next) => {
                    let into_frames;
                    Fiber { main, frames: into_frames, stack, handlers, origin, thrown_at, held } = next;
                    *frames = into_frames;
                    true
                }
                None => false,
            }
        }};
    }

    loop {
        // Only the script ends without "Return"
        let ended = frames.last().map_or(true, |f| {
            f.ip >= program.functions[f.function].chunk.code.len()
        });
        if ended {
            let on = match main {
                true if !tasks.others() => break,
                true => switch!(true, Why::WaitAll),
                false => switch!(false, Why::Done),
            };
            if !on {
                break;
            }
            continue;
        }
        let Some(frame) = frames.last_mut() else { break };
        let function = &program.functions[frame.function];
        let chunk = &function.chunk;
        let op = chunk.code[frame.ip];
        *line = chunk.lines[frame.ip];
        if crate::meter::over() {
            let locals = frames.iter().flat_map(|f| f.slots.iter());
            heap.collect(stack.iter().chain(statics.iter()).chain(locals).chain(roots(&tasks)));
            if let Some(message) = crate::meter::still_over() {
                return Err(message);
            }
        }
        let Some(frame) = frames.last_mut() else { break };
        frame.ip += 1;
        match op {
            Op::Constant(i) => stack.push(chunk.constants[i].clone()),
            Op::Load(slot) => match frame.slots.get(slot) {
                Some(Value::Nothing) | None => return Err("variable has no value yet".into()),
                Some(v) => stack.push(v.clone()),
            },
            Op::Store(slot) => {
                if slot >= frame.slots.len() {
                    frame.slots.resize(slot + 1, Value::Nothing);
                }
                frame.slots[slot] = pop(&mut stack)?;
            }
            Op::Pop => {
                pop(&mut stack)?;
            }
            Op::Jump(target) => frame.ip = target,
            Op::JumpIfFalse(target) => match pop(&mut stack)? {
                Value::Bool(false) => frame.ip = target,
                Value::Bool(true) => {}
                v => return Err(format!("expected Bool, found '{v}'")),
            },
            Op::Not => match pop(&mut stack)? {
                Value::Bool(v) => stack.push(Value::Bool(!v)),
                _ => return Err("'not' needs a Bool".into()),
            },
            Op::BitNot => match pop(&mut stack)? {
                Value::Int(v) => stack.push(Value::Int(!v)),
                _ => return Err("'~' needs an Int".into()),
            },
            Op::Neg => match pop(&mut stack)? {
                Value::Int(v) => stack.push(Value::Int(v.checked_neg().ok_or("integer overflow")?)),
                Value::Float(v) => stack.push(Value::Float(-v)),
                Value::Decimal(v) => stack.push(Value::Decimal(v.negate()?.into())),
                _ => return Err("'-' needs a number".into()),
            },
            Op::Fit(limit) => {
                let value = pop(&mut stack)?;
                stack.push(limit.fit(value)?);
            }
            Op::ToDecimal => {
                let value = match pop(&mut stack)? {
                    Value::Int(v) => Value::Decimal(Decimal::from_int(v).into()),
                    Value::Str(s) => Decimal::parse(s.trim())
                        .map_or(Value::Null, |d| Value::Decimal(d.into())),
                    v @ (Value::Decimal(_) | Value::Null) => v,
                    _ => return Err("internal error: cannot make a Decimal".into()),
                };
                stack.push(value);
            }
            Op::ToInt => {
                let value = match pop(&mut stack)? {
                    Value::Float(v) => Value::Int(truncate(v)?),
                    Value::Decimal(v) => Value::Int(v.to_int().ok_or("integer overflow")?),
                    Value::ULong(v) => Value::Int(i64::try_from(v).map_err(|_| "integer overflow")?),
                    Value::Str(s) => text_ops::parse_int(&s).map_or(Value::Null, Value::Int),
                    v => v,
                };
                stack.push(value);
            }
            Op::ToFloat => {
                let value = match pop(&mut stack)? {
                    Value::Int(v) => Value::Float(v as f64),
                    Value::ULong(v) => Value::Float(v as f64),
                    Value::Decimal(v) => v.to_string().parse().map_or(Value::Null, Value::Float),
                    // "inf" and "nan" do not count as numbers here
                    Value::Str(s) => text_ops::parse_float(&s)
                        .map_or(Value::Null, Value::Float),
                    v => v,
                };
                stack.push(value);
            }
            Op::ToString => {
                let text = heap.show(&pop(&mut stack)?);
                stack.push(Value::Str(text.into()));
            }
            Op::Builtin(builtin) => {
                // The scheduler's own, and a sleep that others can use
                let why = match builtin {
                    Builtin::TaskStart => {
                        let fields = heap.fields(pop_handle(&mut stack)?)?;
                        let Some(&Value::Int(index)) = fields.first() else {
                            return Err("internal error: not a function".into());
                        };
                        let slots = fields[1..].to_vec();
                        tasks.start(Fiber {
                            main: false,
                            frames: vec![Frame { function: index as usize, ip: 0, slots }],
                            stack: Vec::new(),
                            handlers: Vec::new(),
                            origin: Vec::new(),
                            thrown_at: 0,
                            held: Vec::new(),
                        });
                        stack.push(Value::Nothing);
                        continue;
                    }
                    Builtin::TaskNumber => {
                        stack.push(Value::Int(tasks.number()));
                        continue;
                    }
                    Builtin::TaskPark | Builtin::TaskWake => {
                        let Value::Int(number) = pop(&mut stack)? else {
                            return Err("internal error: not a task's number".into());
                        };
                        if builtin == Builtin::TaskWake {
                            tasks.wake(number);
                            stack.push(Value::Nothing);
                            continue;
                        }
                        Some(Why::Park(number))
                    }
                    Builtin::TaskPause => Some(Why::Pause),
                    Builtin::TimeSleep if tasks.others() => {
                        let Value::Int(time) = pop(&mut stack)? else {
                            return Err("internal error: not a time".into());
                        };
                        out.flush().map_err(|e| e.to_string())?;
                        Some(Why::Sleep(time))
                    }
                    _ => None,
                };
                if let Some(why) = why {
                    stack.push(Value::Nothing); // What the call gives, once it goes on
                    if !switch!(true, why) {
                        break;
                    }
                    continue;
                }
                // Collect while the arguments are still on the stack
                if builtin == crate::builtins::Builtin::Collect || builtin.allocates() && heap.is_full() {
                    let locals = frames.iter().flat_map(|f| f.slots.iter());
                    heap.collect(stack.iter().chain(statics.iter()).chain(locals).chain(roots(&tasks)));
                }
                builtin.call(&mut stack, heap, input, out)?;
            }
            Op::Is(test) => {
                let found = match (test, pop(&mut stack)?) {
                    (TypeTest::Int, Value::Int(_)) => true,
                    (TypeTest::Float, Value::Float(_)) => true,
                    (TypeTest::Decimal, Value::Decimal(_)) => true,
                    (TypeTest::ULong, Value::ULong(_)) => true,
                    (TypeTest::Bool, Value::Bool(_)) => true,
                    (TypeTest::Char, Value::Char(_)) => true,
                    (TypeTest::Str, Value::Str(_)) => true,
                    (TypeTest::List, Value::Object(handle)) => heap.class_of(handle)? == LIST,
                    (TypeTest::Classes(set), Value::Object(handle)) => {
                        let class = heap.class_of(handle)?; // Arrays have no class
                        program.class_sets.get(set).and_then(|s| s.get(class)) == Some(&true)
                    }
                    _ => false,
                };
                stack.push(Value::Bool(found));
            }
            Op::Concat(count) => {
                let start = stack.len() - count;
                let text: String = stack.drain(start..).map(|v| heap.show(&v)).collect();
                stack.push(Value::Str(text.into()));
            }
            // The arguments are already on the stack; they become the first slots of the new frame
            Op::Call(index) => {
                let start = stack.len() - program.functions[index].arity;
                let arguments = stack.split_off(start);
                if frames.len() >= 10_000 {
                    return Err("stack overflow".into());
                }
                frames.push(Frame { function: index, ip: 0, slots: arguments });
            }
            // A new object. Collection happens only at points like this, where every live value can be found
            Op::New(class) => {
                if heap.is_full() {
                    // Roots: the stack and the variables of every frame
                    let locals = frames.iter().flat_map(|f| f.slots.iter());
                    heap.collect(stack.iter().chain(statics.iter()).chain(locals).chain(roots(&tasks)));
                }
                stack.push(Value::Object(heap.allocate(class, program.field_counts[class])));
            }
            Op::GetField(index) => match pop(&mut stack)? {
                Value::Object(handle) => match heap.fields(handle)?.get(index).ok_or(NO_SUCH)? {
                    Value::Nothing => return Err("field has no value yet".into()),
                    value => stack.push(value.clone()),
                },
                _ => return Err("internal error: not an object".into()),
            },
            Op::SetField(index) => {
                let value = pop(&mut stack)?;
                match pop(&mut stack)? {
                    Value::Object(handle) => *heap.fields(handle)?.get_mut(index).ok_or(NO_SUCH)? = value,
                    _ => return Err("internal error: not an object".into()),
                }
            }
            // Virtual call: the slot number is fixed, the function in it depends on the object
            Op::Invoke(slot, count) => {
                // The object's real class decides which method runs
                let start = stack.len() - count;
                let Value::Object(handle) = stack[start] else {
                    return Err("internal error: not an object".into());
                };
                let index = *program.vtables.get(heap.class_of(handle)?)
                    .and_then(|table| table.get(slot))
                    .ok_or(NO_SUCH)?;
                let arguments = stack.split_off(start);
                if frames.len() >= 10_000 {
                    return Err("stack overflow".into());
                }
                frames.push(Frame { function: index, ip: 0, slots: arguments });
            }
            Op::InvokeNamed(name, count) => {
                let start = stack.len() - count;
                let Value::Object(handle) = stack[start] else {
                    return Err("internal error: not an object".into());
                };
                let index = *program.named.get(heap.class_of(handle)?)
                    .and_then(|table| table.get(&name))
                    .ok_or(NO_SUCH)?;
                let arguments = stack.split_off(start);
                if frames.len() >= 10_000 {
                    return Err("stack overflow".into());
                }
                frames.push(Frame { function: index, ip: 0, slots: arguments });
            }
            Op::CheckInvariant => {
                let object = frame.slots.first().ok_or(NO_SUCH)?.clone();
                let Value::Object(handle) = object else {
                    return Err("internal error: not an object".into());
                };
                // A call from inside the same object is not checked: the object
                // may be half-way through a change
                let internal = frames.len() >= 2 && {
                    let caller = &frames[frames.len() - 2];
                    program.functions[caller.function].is_method
                        && caller.slots.first() == Some(&object)
                };
                match *program.invariants.get(heap.class_of(handle)?).ok_or(NO_SUCH)? {
                    Some(index) if !internal => {
                        frames.push(Frame { function: index, ip: 0, slots: vec![object] });
                    }
                    _ => stack.push(Value::Nothing),
                }
            }
            Op::Invariant => {
                if pop(&mut stack)? != Value::Bool(true) {
                    return Err(format!("'invariant' failed in '{}'", function.name));
                }
            }
            Op::NewList(count) => {
                if heap.is_full() {
                    let locals = frames.iter().flat_map(|f| f.slots.iter());
                    heap.collect(stack.iter().chain(statics.iter()).chain(locals).chain(roots(&tasks)));
                }
                let handle = heap.allocate(LIST, 0);
                *heap.fields(handle)? = stack.split_off(stack.len() - count);
                stack.push(Value::Object(handle));
            }
            Op::NewMap(count) => {
                if heap.is_full() {
                    let locals = frames.iter().flat_map(|f| f.slots.iter());
                    heap.collect(stack.iter().chain(statics.iter()).chain(locals).chain(roots(&tasks)));
                }
                let handle = heap.allocate(MAP, 0);
                let mut pairs = stack.split_off(stack.len() - count * 2).into_iter();
                while let (Some(key), Some(value)) = (pairs.next(), pairs.next()) {
                    heap.map_set(handle, key, value)?;
                }
                stack.push(Value::Object(handle));
            }
            Op::Assert => {
                if pop(&mut stack)? != Value::Bool(true) {
                    return Err("assert failed".into());
                }
            }
            Op::Step => {
                if pop(&mut stack)? != Value::Bool(true) {
                    return Err("the step of a range cannot be 0".into());
                }
            }
            Op::AssertEq => {
                let right = pop(&mut stack)?;
                let left = pop(&mut stack)?;
                if !heap.equals(&left, &right) {
                    let (left, right) = (heap.show(&left), heap.show(&right));
                    return Err(format!("assert failed: left is {left}, right is {right}"));
                }
            }
            Op::HoldTrace => held.push((thrown_at, origin.clone())),
            Op::RestoreTrace => {
                (thrown_at, origin) = held.pop().ok_or("internal error: no trace")?;
            }
            Op::Try(target) => handlers.push((frames.len(), stack.len(), target)),
            Op::EndTry => {
                handlers.pop();
            }
            // Throwing drops frames until the latest "try" is reached, cuts the stack back
            // to what it was there, and continues at the catch code
            Op::Throw | Op::Rethrow => {
                if op == Op::Throw {
                    thrown_at = *line;
                    origin = positions(frames);
                }
                let error = pop(&mut stack)?;
                let Some((depth, height, target)) = handlers.pop() else {
                    let Value::Object(handle) = error else {
                        return Err("internal error: not an Error".into());
                    };
                    *line = thrown_at;
                    *thrown = std::mem::take(&mut origin);
                    let name = heap.shapes.get(heap.class_of(handle)?).ok_or(NO_SUCH)?.name.clone();
                    let message = heap.fields(handle)?.first().ok_or(NO_SUCH)?.to_string();
                    return Err(format!("uncaught {name}: {message}"));
                };
                frames.truncate(depth);
                stack.truncate(height);
                stack.push(error);
                if let Some(frame) = frames.last_mut() {
                    frame.ip = target;
                }
            }
            Op::MakeClosure(index, count) => {
                if heap.is_full() {
                    let locals = frames.iter().flat_map(|f| f.slots.iter());
                    heap.collect(stack.iter().chain(statics.iter()).chain(locals).chain(roots(&tasks)));
                }
                let handle = heap.allocate(CLOSURE, 0);
                let mut fields = vec![Value::Int(index as i64)];
                fields.extend(stack.split_off(stack.len() - count));
                *heap.fields(handle)? = fields;
                stack.push(Value::Object(handle));
            }
            Op::CallValue(count) => {
                let mut arguments = stack.split_off(stack.len() - count);
                let fields = heap.fields(pop_handle(&mut stack)?)?;
                let Some(&Value::Int(index)) = fields.first() else {
                    return Err("internal error: not a function".into());
                };
                arguments.splice(0..0, fields[1..].iter().cloned());
                let index = index as usize;
                if index >= program.functions.len() {
                    return Err("this function no longer exists".into());
                }
                if frames.len() >= 10_000 {
                    return Err("stack overflow".into());
                }
                frames.push(Frame { function: index, ip: 0, slots: arguments });
            }
            Op::NewArray(count) | Op::NewTuple(count) => {
                if heap.is_full() {
                    let locals = frames.iter().flat_map(|f| f.slots.iter());
                    heap.collect(stack.iter().chain(statics.iter()).chain(locals).chain(roots(&tasks)));
                }
                let kind = if matches!(op, Op::NewTuple(_)) { TUPLE } else { ARRAY };
                let handle = heap.allocate(kind, 0);
                *heap.fields(handle)? = stack.split_off(stack.len() - count);
                stack.push(Value::Object(handle));
            }
            Op::Args => {
                let handle = heap.allocate(ARRAY, 0);
                *heap.fields(handle)? =
                    args.iter().map(|a| Value::Str(a.as_str().into())).collect();
                stack.push(Value::Object(handle));
            }
            Op::GetIndex => {
                let index = pop(&mut stack)?;
                if let Some(Value::Str(text)) = stack.last().cloned() {
                    stack.pop();
                    let Value::Int(index) = index else {
                        return Err("internal error: not an Int".into());
                    };
                    stack.push(Value::Char(text_ops::char_at(&text, index)?));
                    continue;
                }
                let handle = pop_handle(&mut stack)?;
                let value = if heap.class_of(handle)? == MAP {
                    heap.map_get(handle, &index)?.unwrap_or(Value::Null)
                } else {
                    let Value::Int(index) = index else {
                        return Err("internal error: not an Int".into());
                    };
                    let items = heap.fields(handle)?;
                    items[position(index, items.len())?].clone()
                };
                stack.push(value);
            }
            Op::Slice(inclusive) => {
                // The operands stay on the stack while the collector runs
                if heap.is_full() {
                    let locals = frames.iter().flat_map(|f| f.slots.iter());
                    heap.collect(stack.iter().chain(statics.iter()).chain(locals).chain(roots(&tasks)));
                }
                let (Value::Int(to), Value::Int(from)) = (pop(&mut stack)?, pop(&mut stack)?) else {
                    return Err("internal error: not an Int".into());
                };
                let value = match pop(&mut stack)? {
                    Value::Str(text) => {
                        Value::Str(text_ops::slice(&text, from, to, inclusive)?)
                    }
                    Value::Object(handle) => {
                        let class = heap.class_of(handle)?;
                        let items = heap.fields(handle)?;
                        let (start, end) = slice_range(from, to, inclusive, items.len())?;
                        let part = items[start..end].to_vec();
                        let copy = heap.allocate(class, 0);
                        *heap.fields(copy)? = part;
                        Value::Object(copy)
                    }
                    _ => return Err("internal error: nothing to slice".into()),
                };
                stack.push(value);
            }
            Op::SetIndex => {
                let value = pop(&mut stack)?;
                let index = pop(&mut stack)?;
                let handle = pop_handle(&mut stack)?;
                if heap.class_of(handle)? == MAP {
                    heap.map_set(handle, index, value)?;
                } else {
                    let Value::Int(index) = index else {
                        return Err("internal error: not an Int".into());
                    };
                    let items = heap.fields(handle)?;
                    let at = position(index, items.len())?;
                    items[at] = value;
                }
            }
            Op::Length => {
                let length = match pop(&mut stack)? {
                    Value::Str(text) => text.count(),
                    Value::Object(handle) if heap.class_of(handle)? == MAP => {
                        heap.map_len(handle)
                    }
                    Value::Object(handle) => heap.fields(handle)?.len(),
                    _ => return Err("internal error: nothing to measure".into()),
                };
                stack.push(Value::Int(length as i64));
            }
            // One that nothing was stored in yet holds no value
            Op::LoadStatic(index) => {
                stack.push(statics.get(index).cloned().unwrap_or(Value::Nothing))
            }
            Op::StoreStatic(index) => {
                if index >= statics.len() {
                    statics.resize(index + 1, Value::Nothing);
                }
                statics[index] = pop(&mut stack)?;
            }
            Op::Return => {
                frames.pop(); // The return value stays on the stack
                while handlers.last().map_or(false, |h| h.0 > frames.len()) {
                    handlers.pop();
                }
            }
            Op::Require | Op::Ensure => {
                if pop(&mut stack)? != Value::Bool(true) {
                    let kind = if op == Op::Require { "requires" } else { "ensures" };
                    return Err(format!("'{kind}' contract failed in '{}'", function.name));
                }
            }
            Op::MissingReturn => {
                return Err(format!("'{}' ended without 'return'", function.name));
            }
            Op::Eq | Op::NotEq => {
                let right = pop(&mut stack)?;
                let left = pop(&mut stack)?;
                let equal = match (&left, &right) {
                    (Value::Decimal(d), Value::Int(i)) | (Value::Int(i), Value::Decimal(d)) => {
                        **d == Decimal::from_int(*i)
                    }
                    (Value::ULong(u), Value::Int(i)) | (Value::Int(i), Value::ULong(u)) => {
                        u64::try_from(*i).map_or(false, |i| i == *u)
                    }
                    _ => heap.equals(&left, &right),
                };
                stack.push(Value::Bool(equal == (op == Op::Eq)));
            }
            _ => {
                let right = pop(&mut stack)?;
                let left = pop(&mut stack)?;
                stack.push(binary(op, left, right)?);
            }
        }
    }
    Ok(())
    })();
    // An error in a task: the trace is the task's, but what the script holds
    // is given back, for the REPL to keep its variables
    let stuck = matches!(&result, Err(message) if message == crate::tasks::DEADLOCK);
    if result.is_err() && (!main || stuck) {
        if !stuck && thrown.is_empty() {
            *thrown = positions(frames);
        }
        if let Some(script) = tasks.take(|fiber| fiber.main) {
            *frames = script.frames;
            if stuck {
                // Shows where the program's own code waits: the script, or
                // when it has ended, one of the tasks
                let other = match user_line(program, frames) {
                    Some(_) => None,
                    None => tasks.take(|fiber| user_line(program, &fiber.frames).is_some()),
                };
                let waits = other.as_ref().map_or(&*frames, |fiber| &fiber.frames);
                if let Some(at) = user_line(program, waits) {
                    *line = at;
                    *thrown = positions(waits);
                }
            }
        }
    }
    result
}

// The arithmetic and comparisons of two values
// No implicit conversion: both sides must have the same type
fn binary(op: Op, left: Value, right: Value) -> Result<Value, String> {
    use Value::{Char, Decimal as Dec, Float, Int, Str, ULong};
    let int = |v: Option<i64>| v.map(Int).ok_or_else(|| "integer overflow".to_string());
    match (op, left, right) {
        (Op::Add, Int(a), Int(b)) => int(a.checked_add(b)),
        (Op::Sub, Int(a), Int(b)) => int(a.checked_sub(b)),
        (Op::Mul, Int(a), Int(b)) => int(a.checked_mul(b)),
        (Op::Div | Op::Rem, Int(_), Int(0)) => Err("division by zero".into()),
        (Op::Div, Int(a), Int(b)) => int(a.checked_div(b)),
        (Op::Rem, Int(a), Int(b)) => int(a.checked_rem(b)),
        (Op::BitOr, Int(a), Int(b)) => Ok(Int(a | b)),
        (Op::BitXor, Int(a), Int(b)) => Ok(Int(a ^ b)),
        (Op::BitAnd, Int(a), Int(b)) => Ok(Int(a & b)),
        (Op::Shl | Op::Shr, Int(_), Int(b)) if !(0..64).contains(&b) => {
            Err(format!("cannot shift by {b}: use 0 to 63"))
        }
        (Op::Shl, Int(a), Int(b)) => Ok(Int(a << b)),
        (Op::Shr, Int(a), Int(b)) => Ok(Int(a >> b)),
        (Op::Pow, Int(_), Int(b)) if b < 0 => Err("an Int cannot take a negative power".into()),
        (Op::Pow, Int(a), Int(b)) => int(power(a, b)),
        (Op::Pow, Float(a), Float(b)) => Ok(Float(a.powf(b))),
        (Op::Add, Dec(a), Dec(b)) => a.add(*b).map(|d| Dec(d.into())),
        (Op::Sub, Dec(a), Dec(b)) => a.sub(*b).map(|d| Dec(d.into())),
        (Op::Mul, Dec(a), Dec(b)) => a.mul(*b).map(|d| Dec(d.into())),
        (Op::Div, Dec(a), Dec(b)) => a.div(*b).map(|d| Dec(d.into())),
        (Op::Rem, Dec(a), Dec(b)) => a.rem(*b).map(|d| Dec(d.into())),
        (op, Dec(a), Dec(b)) => compare(op, *a, *b),
        (op, ULong(a), ULong(b)) => unsigned(op, a.into(), b.into()),
        (op, ULong(a), Int(b)) => unsigned(op, a.into(), b.into()),
        (op, Int(a), ULong(b)) => unsigned(op, a.into(), b.into()),
        (op, Dec(a), Int(b)) => binary(op, Dec(a), Dec(Decimal::from_int(b).into())),
        (op, Int(a), Dec(b)) => binary(op, Dec(Decimal::from_int(a).into()), Dec(b)),
        (Op::Add, Float(a), Float(b)) => Ok(Float(a + b)),
        (Op::Sub, Float(a), Float(b)) => Ok(Float(a - b)),
        (Op::Mul, Float(a), Float(b)) => Ok(Float(a * b)),
        (Op::Div, Float(a), Float(b)) => Ok(Float(a / b)),
        (Op::Rem, Float(a), Float(b)) => Ok(Float(a % b)),
        (Op::Add, Str(a), Str(b)) => Ok(Str(format!("{a}{b}").into())),
        (op, Int(a), Int(b)) => compare(op, a, b),
        (op, Float(a), Float(b)) => compare(op, a, b),
        (op, Char(a), Char(b)) => compare(op, a, b),
        (op, Str(a), Str(b)) => compare(op, a, b),
        (op, a, b) => Err(format!("cannot apply {op:?} to '{a}' and '{b}'")),
    }
}

// UnsignedInteger64 with itself or with an Int
fn unsigned(op: Op, a: i128, b: i128) -> Result<Value, String> {
    let code = match op {
        Op::Add => Unsigned::Add,
        Op::Sub => Unsigned::Sub,
        Op::Mul => Unsigned::Mul,
        Op::Div => Unsigned::Div,
        Op::Rem => Unsigned::Rem,
        Op::BitAnd => Unsigned::BitAnd,
        Op::BitOr => Unsigned::BitOr,
        Op::BitXor => Unsigned::BitXor,
        Op::Shl => Unsigned::Shl,
        Op::Shr => Unsigned::Shr,
        Op::Pow => Unsigned::Pow,
        other => return compare(other, a, b),
    };
    numbers::unsigned(code, a, b).map(Value::ULong)
}

fn compare<V: PartialOrd>(op: Op, a: V, b: V) -> Result<Value, String> {
    let result = match op {
        Op::Eq => a == b,
        Op::NotEq => a != b,
        Op::Less => a < b,
        Op::LessEq => a <= b,
        Op::Greater => a > b,
        Op::GreaterEq => a >= b,
        _ => return Err(format!("cannot apply {op:?} to these values")),
    };
    Ok(Value::Bool(result))
}

#[cfg(test)]
mod tests {
    // Names are stable, so no input should ever trip this. It is what stands
    // between a mistake there and a value quietly running other code
    #[test]
    fn a_session_refuses_to_change_what_a_value_still_uses() {
        let shapes = |signature: &str| {
            let mut shapes = super::Shapes::default();
            shapes.functions.insert("lambda|1".into(), signature.into());
            shapes
        };
        let mut session = super::Session::default();
        session.callables = vec![(3, "lambda|1".into())];
        session.remember(shapes("(I64) I64"));
        // Nothing alive yet: anything may follow
        assert!(session.accepts(&super::Shapes::default()).is_ok());
        let value = session.heap.allocate(super::CLOSURE, 1);
        session.heap.fields(value).unwrap()[0] = super::Value::Int(3);
        assert!(session.accepts(&shapes("(I64) I64")).is_ok());
        for other in [shapes("(Str) I64"), super::Shapes::default()] {
            let refused = session.accepts(&other).unwrap_err();
            assert!(refused.contains("'lambda'"), "{refused}");
        }
    }

    use super::*;
    use crate::{compiler::compile, lexer::Lexer, parser::Parser};

    fn output(source: &str) -> Result<String, String> {
        output_with(source, "")
    }

    // Runs a program that reads "typed" from the console
    fn output_with(source: &str, typed: &str) -> Result<String, String> {
        let source = &format!("import Nawa.IO; {source}");
        let tokens = Lexer::new(source).tokenize().map_err(|e| e.message)?;
        let tree = Parser::new(tokens).parse_program().map_err(|e| e.message)?;
        let code = compile(&tree)?;
        let mut out = Vec::new();
        let result = run(&code, &[], &mut typed.as_bytes(), &mut out);
        check_build(source, typed, &out, result.as_ref().err());
        result?;
        String::from_utf8(out).map_err(|e| e.to_string())
    }

    // With NAWA_CHECK_BUILD set, every program of these tests is also built
    // and must behave as here ("list" reports the differences and goes on)
    fn check_build(source: &str, typed: &str, printed: &[u8], failure: Option<&String>) {
        let Ok(mode) = std::env::var("NAWA_CHECK_BUILD") else {
            return;
        };
        if let Err(difference) = crate::llvm::compare_with_vm(source, typed, printed, failure) {
            if mode == "list" {
                eprintln!("GAP: {difference} IN {source}");
            } else {
                panic!("nawa build differs: {difference}\n{source}");
            }
        }
    }

    #[test]
    fn collections_print_and_strings_go_inside_strings() {
        let printed = output(
            "function main() as Void var a = [(1, \"x\")]; echo! a; echo! \"${a} ${[\"k\": 2]}\"; \
             var w = [\"a\", \"b\"]; echo! \"<${w.join(\"}\")}>\"; echo! \"${\"in ${w.join(\"-\")}\"}\"; end",
        )
        .unwrap();
        assert_eq!(printed, "[(1, x)]\n[(1, x)] [k: 2]\n<a}b>\nin a-b\n");
    }

    #[test]
    fn a_variable_may_be_declared_without_a_value() {
        assert_eq!(output("function main() as Void var x as Int; x = 2; echo! x; end").unwrap(), "2\n");
        let error = output(
            "function main() as Void for i in 0..1 do var x as Int; if i == 0 then x = 7; end echo! x; end end",
        )
        .unwrap_err();
        assert!(error.contains("variable has no value yet"), "{error}");
    }

    #[test]
    fn loops_and_interpolation() {
        let source = "var t = 0; for i in 1..5 do if i == 2 then continue; end \
                      if i == 4 then break; end t += i; end echo! \"t=${t}\";";
        assert_eq!(output(source).unwrap(), "t=4\n");
    }

    #[test]
    fn short_circuit_and_errors() {
        assert_eq!(output("echo! false and 1 / 0 == 1;").unwrap(), "false\n");
        assert!(output("echo! 1 / 0;").is_err());
        assert!(output("echo! 1 + 2.0;").is_err());
        assert!(output("const x = 1; x = 2;").is_err());
    }

    #[test]
    fn functions_and_contracts() {
        let source = "function add(a as Int, b as Int = 10) as Int \
                      requires a > 0 ensures result == old(a) + b return a + b; end \
                      echo! add(1); echo! add(b = 2, a = 5);";
        assert_eq!(output(source).unwrap(), "11\n7\n");
        let bad = "function f(a as Int) as Int requires a > 0 return a; end echo! f(0);";
        assert!(output(bad).unwrap_err().contains("requires"));
        let wrong = "function g() as Int ensures result > 0 return 0; end echo! g();";
        assert!(output(wrong).unwrap_err().contains("ensures"));
    }

    #[test]
    fn type_errors_stop_before_running() {
        for source in [
            "var x as Int = \"hello\";",
            "function f(a as Int) as Int return a; end echo! f(true);",
            "function f() as Int return 1.5; end",
            "function f(a as Int) as Int if a > 0 then return a; end end",
            "function f() as Void requires 1 end",
        ] {
            assert!(output(source).is_err(), "{source}");
        }
        // Nothing is printed when a later line has a type error
        assert!(output("echo! 1; var y as Bool = 2;").unwrap_err().contains("expected Bool"));
    }

    const COUNTER: &str = "class Counter \
        private var value as Int = 0; end \
        public \
          function Counter(start as Int = 0) as Self requires start >= 0 self.value = start; end \
          function add(step as Int = 1) as Void ensures self.value == old(self.value) + step \
            self.value += step; end \
          function get() as Int return self.value; end \
        end end ";

    #[test]
    fn objects_keep_their_state() {
        let source = format!("{COUNTER} var a = new Counter(); var b = new Counter(start = 10); \
            a.add(); a.add(step = 4); echo! \"${{a.get()}} ${{b.get()}}\";");
        assert_eq!(output(&source).unwrap(), "5 10\n");
    }

    #[test]
    fn class_errors() {
        for bad in ["var a = new Counter(); echo! a.value;", "new Counter(-1);",
                    "var a = new Counter(); echo! a;", "new Counter().nothing();"] {
            assert!(output(&format!("{COUNTER}{bad}")).is_err(), "{bad}");
        }
    }

    #[test]
    fn many_objects_and_group_assignment() {
        let source = "class P private var a as Int; var b as Int; end public \
            function P(x as Int) as Self self.(a, b) = (x, x * 2); end \
            function sum() as Int return self.a + self.b; end end end \
            var kept = new P(1); for i in 1..10000 do var t = new P(i); end echo! kept.sum();";
        assert_eq!(output(source).unwrap(), "3\n");
    }

    const ANIMALS: &str = "open class Animal \
        private var name as String; end \
        public \
          function Animal(name as String = \"x\") as Self self.name = name; end \
          open function speak() as String return \"...\"; end \
          function intro() as String return self.name + \": \" + self.speak(); end \
          open function eat(n as Int = 1) as Int requires n > 0 return n; end \
        end end \
        class Dog inherits Animal public \
          function Dog() as Self super(\"Rex\"); end \
          override function speak() as String return \"Woof \" + super.speak(); end \
          override function eat(n as Int) as Int return n * 2; end \
        end end ";

    #[test]
    fn child_methods_run_through_the_parent_type() {
        let source = format!("{ANIMALS} var a as Animal = new Dog(); \
            echo! a.intro(); echo! a.eat();");
        assert_eq!(output(&source).unwrap(), "Rex: Woof ...\n2\n");
    }

    #[test]
    fn overrides_inherit_contracts() {
        let error = output(&format!("{ANIMALS} new Dog().eat(0);")).unwrap_err();
        assert!(error.contains("requires"), "{error}");
    }

    #[test]
    fn inheritance_errors() {
        for bad in [
            "class A end class B inherits A end",
            "open class A inherits A end",
            "open class A public function f() as Void end end end \
             class B inherits A public override function f() as Void end end end",
            "open class A public function A(x as Int) as Self end end end \
             class B inherits A public function B() as Self end end end",
            "var d as Dog = new Animal();",
        ] {
            assert!(output(&format!("{ANIMALS}{bad}")).is_err(), "{bad}");
        }
    }

    const BOX: &str = "open class Box invariant self.size >= 0 \
        private var size as Int = 0; end \
        public \
          function add(n as Int) as Void self.size += n; end \
          function swing() as Void self.size = -1; self.add(2); end \
        end end \
        class Small inherits Box invariant self.marker < 1 \
          public var marker as Int = 0; \
            function grow() as Void self.marker = 5; end end end ";

    #[test]
    fn invariants_are_checked_for_outside_calls() {
        let fine = format!("{BOX} var b = new Box(); b.swing(); echo! 1;");
        assert_eq!(output(&fine).unwrap(), "1\n");
        for bad in ["new Box().add(-1);", "new Small().add(-1);", "new Small().grow();"] {
            let error = output(&format!("{BOX}{bad}")).unwrap_err();
            assert!(error.contains("invariant"), "{bad}: {error}");
        }
    }

    #[test]
    fn invariants_are_checked_after_construction() {
        let source = "class A invariant self.x > 0 public var x as Int = 0; end end new A();";
        assert!(output(source).unwrap_err().contains("invariant"));
    }

    const SPEAKERS: &str = "interface ISpeak function speak(times as Int) as String; end \
        class Cat implements ISpeak public \
          function speak(times as Int) as String return \"meow ${times}\"; end end end \
        class Dog implements ISpeak public \
          function other() as Void end \
          function speak(times as Int) as String return \"woof ${times}\"; end end end \
        function say(s as ISpeak) as Void echo! s.speak(times = 2); end ";

    #[test]
    fn calls_through_an_interface() {
        let source = format!("{SPEAKERS} say(new Cat()); say(new Dog());");
        assert_eq!(output(&source).unwrap(), "meow 2\nwoof 2\n");
    }

    #[test]
    fn interface_errors() {
        for bad in ["class X implements ISpeak end", "var s = new ISpeak();",
                    "var s as ISpeak = new Dog(); s.other();"] {
            assert!(output(&format!("{SPEAKERS}{bad}")).is_err(), "{bad}");
        }
    }

    #[test]
    fn open_constructors_cannot_let_self_escape() {
        for body in ["self.f();", "take(self);", "var me = self;"] {
            let source = format!("function take(a as A) as Void end \
                open class A public function A() as Self {body} end \
                open function f() as Void end end end");
            assert!(output(&source).unwrap_err().contains("constructor"), "{body}");
        }
    }

    #[test]
    fn arrays_work() {
        let source = "var a = [1, 2]; a.add(3); a[0] += 10; var total = 0; \
                      for i in 0..<a.length do total += a[i]; end echo! total; \
                      var names as Array of String = []; echo! names.length;";
        assert_eq!(output(source).unwrap(), "16\n0\n");
    }

    #[test]
    fn array_errors() {
        assert!(output("var a = [1]; echo! a[1];").unwrap_err().contains("out of range"));
        assert!(output("var a = [1]; echo! a[-1];").unwrap_err().contains("out of range"));
        for bad in ["var a = [];", "var a = [1, true];", "var a = [1]; a.add(\"x\");",
                    "var a = [function(x as Int) => x]; echo! a;"] {
            assert!(output(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn arrays_survive_collection() {
        let source = "var keep = [[7]]; for i in 1..1000 do var t = [i, i]; end echo! keep[0][0];";
        assert_eq!(output(source).unwrap(), "7\n");
    }

    #[test]
    fn fields_change_only_through_self() {
        let class = "class A public var x as Int = 1; var list as Array of Int = []; end end ";
        for bad in ["var a = new A(); a.x = 2;", "var a = new A(); a.list.add(2);"] {
            assert!(output(&format!("{class}{bad}")).is_err(), "{bad}");
        }
        let read = format!("{class}var a = new A(); echo! a.x;");
        assert_eq!(output(&read).unwrap(), "1\n");
    }

    const GENDER: &str = "enum Gender as String define N as \"None\"; define M as \"Male\"; end ";

    #[test]
    fn enums() {
        let source = format!("{GENDER} var g as Gender = Gender.M; \
            echo! g; echo! g == Gender.M; echo! g != Gender.N;");
        assert_eq!(output(&source).unwrap(), "Male\ntrue\ntrue\n");
        for bad in ["var g as Gender = \"Male\";", "echo! Gender.X;", "Gender.M = Gender.N;"] {
            assert!(output(&format!("{GENDER}{bad}")).is_err(), "{bad}");
        }
    }

    const COUNTED: &str = "class H \
        private static var count as Int = 0; static var all as Array of Int = []; end \
        public \
          function H() as Self H.count += 1; H.all.add(H.count); end \
          static function total() as Int return H.count; end \
          static function last() as Int return H.all[H.all.length - 1]; end \
        end end ";

    #[test]
    fn statics_are_shared_and_survive_collection() {
        let source = format!("{COUNTED} for i in 1..500 do var x = new H(); end \
            echo! H.total(); echo! H.last();");
        assert_eq!(output(&source).unwrap(), "500\n500\n");
    }

    #[test]
    fn static_errors() {
        for bad in ["echo! H.count;", "H.count = 5;", "var x = new H(); x.total();",
                    "echo! H.nothing();"] {
            assert!(output(&format!("{COUNTED}{bad}")).is_err(), "{bad}");
        }
        assert!(output("class A static var y as Int = 1; end").is_err());
        let own = "class A public static function f() as Int return self.x; end end end";
        assert!(output(own).is_err());
    }

    #[test]
    fn public_statics_are_read_only_outside() {
        let class = "class A public static var x as Int = -3; end end ";
        assert_eq!(output(&format!("{class}echo! A.x;")).unwrap(), "-3\n");
        assert!(output(&format!("{class}A.x = 1;")).is_err());
    }

    const SWAP: &str = "macro swap!(a as Expr, b as Expr) var temp = a; a = b; b = temp; end \
                        macro show!(x as Expr) echo! \"value: ${x}\"; end ";

    #[test]
    fn macros_expand_and_nest() {
        let source = format!("{SWAP} var x = 1; var y = 2; swap! x, y; show! x * 10 + y;");
        assert_eq!(output(&source).unwrap(), "value: 21\n");
    }

    #[test]
    fn macros_are_hygienic() {
        // The caller's "temp" must not be captured by the macro's "temp"
        let source = format!("{SWAP} var temp = 1; var y = 2; swap! temp, y; \
            echo! temp; echo! y;");
        assert_eq!(output(&source).unwrap(), "2\n1\n");
    }

    #[test]
    fn macro_errors() {
        for bad in [
            "macro a!() a!; end",
            "macro a!() echo! secret; end",
            "macro a!() return; end",
            "macro echo!(x as Expr) end",
            "missing! 1;",
            "var x = 1; swap! x;",
            "var x = 1; swap! x, 2;",
        ] {
            assert!(output(&format!("{SWAP}{bad}")).is_err(), "{bad}");
        }
        // An argument that cannot be assigned to is the program's mistake, not ours
        let said = output(&format!("{SWAP}var x = 1; swap! x, 2;")).unwrap_err();
        assert!(said.to_string().contains("cannot assign"), "{said}");
    }

    #[test]
    fn constants() {
        let source = "const LIMIT = 10; class A public const NAME as String = \"nawa\"; end end \
                      function f() as Int return LIMIT * 2; end \
                      echo! f(); echo! A.NAME;";
        assert_eq!(output(source).unwrap(), "20\nnawa\n");
        assert!(output("const X = 1; function f() as Void X = 2; end").is_err());
        assert!(output("class A public const N = 1; function f() as Void A.N = 2; end end end")
            .is_err());
    }

    #[test]
    fn unknown_modules_are_rejected() {
        let error = output("import Nawa.Magic;").unwrap_err();
        assert!(error.contains("unknown module"), "{error}");
    }

    #[test]
    fn approximate_float_comparison() {
        let source = "import Nawa.Math; \
            function f(a as Float) as Float ensures Math.approxEqual(result * a, 1.0) \
              return 1.0 / a; end \
            echo! 1.0 / 49.0 * 49.0 == 1.0; \
            echo! Math.approxEqual(f(49.0) * 49.0, 1.0); \
            echo! Math.approxEqual(1.0, 1.001); \
            echo! Math.approxEqual(0.1 + 0.2, 0.3);";
        assert_eq!(output(source).unwrap(), "false\ntrue\nfalse\ntrue\n");
    }

    #[test]
    fn math_errors() {
        let missing = output("echo! Math.approxEqual(1.0, 1.0);").unwrap_err();
        assert!(missing.contains("import Nawa.Math"), "{missing}");
        assert!(output("import Nawa.Math; echo! Math.approxEqual(1, 1);").is_err());
    }

    #[test]
    fn match_on_values_ranges_and_enums() {
        let source = "enum C as Int define R as 1; define G as 2; end \
            function grade(n as Int) as String return match n \
              case 100 => \"full\"; case 50..99 => \"pass\"; else => \"fail\"; end; end \
            echo! grade(100); echo! grade(50); echo! grade(-1); \
            var c = C.G; echo! match c case C.R => 10; case C.G => 20; end + 1;";
        assert_eq!(output(source).unwrap(), "full\npass\nfail\n21\n");
    }

    #[test]
    fn match_errors() {
        let e = "enum C as Int define R as 1; define G as 2; end ";
        let missing = output(&format!("{e}echo! match C.R case C.R => 1; end;")).unwrap_err();
        assert!(missing.contains("C.G"), "{missing}");
        for bad in [
            "echo! match 1 case 1 => 2; end;",
            "echo! match 1 case 1 => 2; case 1 => 3; else => 4; end;",
            "echo! match 1 case 1 => 2; else => \"x\"; end;",
            "var n = 1; echo! match 1 case n => 2; else => 3; end;",
        ] {
            assert!(output(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn nullable_values_after_a_check() {
        let source = "class Box public var label as String? = null; end end \
            function first(s as String?) as String \
              if s == null then return \"none\"; end return s + \"!\"; end \
            function long(s as String?) as Bool return s != null and s > \"b\"; end \
            echo! first(null); echo! first(\"a\"); echo! long(null); echo! long(\"c\"); \
            var x as String? = null; echo! x == null; x = \"v\"; \
            if x != null then echo! x; else echo! \"no\"; end \
            var b = new Box(); var l = b.label; if not (l == null) then echo! l; end \
            var a as Array of String? = [null, \"z\"]; echo! a[0] == null; \
            var m = match 1 case 1 => null; else => \"q\"; end; echo! m == null; \
            var i as Int? = 0; while i != null do echo! i + 1; i = null; end";
        assert_eq!(output(source).unwrap(), "none\na!\nfalse\ntrue\ntrue\nv\ntrue\ntrue\n1\n");
    }

    #[test]
    fn null_errors() {
        for bad in [
            "var s as String = null;",
            "var x = null;",
            "var s as String? = null; var t as String = s;",
            "var s as String? = null; echo! s;",
            "var s as String? = null; echo! \"${s}\";",
            "var s as String? = null; echo! s + \"a\";",
            "function f(s as String) as Void end var s as String? = null; f(s);",
            "function f() as String return null; end",
            "var a as Array? of Int = null; echo! a.length;",
            "class C public var n as Int = 1; end end var c as C? = null; echo! c.n;",
            // The check does not survive a new value
            "var s as String? = \"a\"; if s != null then s = null; echo! s; end",
            "var s as String? = \"a\"; var t as String? = null; \
             if s != null then s = t; echo! s; end",
            "var s as String? = \"a\"; if s != null then \
             for i in 0..1 do echo! s; s = null; end end",
            "var s as String? = \"a\"; if s != null then \
             if true then s = null; end echo! s; end",
            // It holds only where the condition does
            "var s as String? = null; if s != null then end echo! s;",
            "var s as String? = null; if s == null then echo! s; end",
            "var s as String? = null; if s != null or true then echo! s; end",
            // A field can change behind our back
            "class C public var s as String? = null; end end \
             var c = new C(); if c.s != null then echo! c.s; end",
        ] {
            assert!(output(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn coalesce_gives_a_default() {
        let source = "var a as String? = null; var b as String? = \"b\"; \
            echo! a ?? \"none\"; echo! b ?? \"none\"; echo! a ?? b ?? \"c\"; \
            echo! a ?? \"x\" == \"x\"; var n as Int? = null; echo! n ?? 2 + 3;";
        assert_eq!(output(source).unwrap(), "none\nb\nb\ntrue\n5\n");
        // The right side is not run when it is not needed
        let lazy = "var a as Int? = 1; echo! a ?? 1 / 0;";
        assert_eq!(output(lazy).unwrap(), "1\n");
    }

    #[test]
    fn coalesce_errors() {
        for bad in [
            "echo! 1 ?? 2;",
            "var a as Int? = 1; echo! a ?? \"x\";",
            "var a as Int? = 1; echo! a ?? null;",
            "var a as Int? = 1; var b as Int? = null; var c as Int = a ?? b;",
        ] {
            assert!(output(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn safe_access_stops_at_null() {
        let source = "class Node public var v as Int = 7; var next as Node? = null; \
              var items as Array of Int = [1, 2]; \
              function twice(n as Int) as Int return n * 2; end \
              function hello() as Void echo! \"hi\"; end end end \
            function loud() as Int echo! \"ran\"; return 1; end \
            var a as Node? = null; var b as Node? = new Node(); \
            echo! a?.v ?? 0; echo! b?.v ?? 0; echo! a?.twice(loud()) ?? -1; \
            echo! b?.twice(loud()) ?? -1; a?.hello(); b?.hello(); \
            echo! b?.next?.v == null; echo! b?.items?.length ?? 0;";
        assert_eq!(output(source).unwrap(), "0\n7\n-1\nran\n2\nhi\ntrue\n2\n");
    }

    #[test]
    fn safe_access_errors() {
        let c = "class C public var v as Int = 1; var items as Array of Int = []; end end ";
        for bad in [
            "var a as C = new C(); echo! a?.v ?? 0;",
            "var a as C? = null; var n as Int = a?.v;",
            "var a as C? = null; a?.v = 2;",
            "var a as C? = null; echo! a?.items.length;",
            "var a as C? = null; a?.items?.add(1);",
        ] {
            assert!(output(&format!("{c}{bad}")).is_err(), "{bad}");
        }
    }

    #[test]
    fn compound_assignment() {
        let source = "class C public var n as Int = 10; static var s as Int = 3; \
              function go() as Void self.n *= 3; self.n /= 2; C.s *= 4; end end end \
            var x as Int = 17; x %= 5; x *= 10; echo! x; var f as Float = 9.0; f /= 2.0; echo! f; \
            var a as Array of Int = [6]; a[0] *= 7; echo! a[0]; \
            var c = new C(); c.go(); echo! c.n; echo! C.s;";
        assert_eq!(output(source).unwrap(), "20\n4.5\n42\n15\n12\n");
    }

    #[test]
    fn compound_assignment_errors() {
        for bad in [
            "var s = \"a\"; s *= 2;",
            "var n as Int? = 2; n *= 2;",
            "var n = 2; n /= 0;",
            "const N = 2; N *= 2;",
        ] {
            assert!(output(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn conversions() {
        let source = "echo! Int(3.9); echo! Int(-3.9); echo! Int(\" 42 \") ?? 0; \
            echo! Int(\"abc\") ?? -1; echo! Float(2); echo! Float(\"2.5\") ?? 0.0; \
            echo! Float(\"nan\") == null; echo! String(7) + String(true) + String('x');";
        assert_eq!(output(source).unwrap(), "3\n-3\n42\n-1\n2.0\n2.5\ntrue\n7truex\n");
    }

    #[test]
    fn conversion_errors() {
        for bad in [
            "var n as Int = Int(\"1\");",
            "echo! Int(true);",
            "var s as String? = null; echo! Int(s) ?? 0;",
            "echo! Int(10000000000000000000.0);",
            "function String(n as Int) as Void end",
        ] {
            assert!(output(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn loops_over_arrays() {
        let source = "var a as Array of Int = [1, 2, 3]; var sum = 0; \
            for x in a do if x == 2 then continue; end a.add(x); sum += x; end \
            echo! sum; echo! a.length; \
            for s in [\"a\", \"b\"] do for t in [\"c\"] do echo! s + t; end end \
            var e as Array of Int = []; for x in e do echo! x; end";
        assert_eq!(output(source).unwrap(), "4\n5\nac\nbc\n");
    }

    #[test]
    fn loop_over_array_errors() {
        for bad in [
            "for x in 5 do end",
            "var a as Array? of Int = null; for x in a do end",
            "for x in [1] do end echo! x;",
            "var s as String? = \"a\"; if s != null then for x in [1, 2] do echo! s; s = null; end end",
        ] {
            assert!(output(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn safe_access_keeps_the_owner_rule() {
        let class = "class Bag public var items as Array? of Int = null; var other as Bag? = null; \
              function mine() as Void self.items = [1]; self.items?.add(2); \
                for x in self.items ?? [] do echo! x; end end";
        let ok = format!("{class} end end new Bag().mine();");
        assert_eq!(output(&ok).unwrap(), "1\n2\n");
        let bad = format!("{class} function theirs() as Void self.other?.items?.add(9); end end end");
        let error = output(&bad).unwrap_err();
        assert!(error.contains("only the owner"), "{error}");
    }

    #[test]
    fn string_methods() {
        let source = "var s = \"  Nawa lang \"; var t = s.trim(); echo! t.length; \
            echo! t.contains(\"wa\"); echo! t.toUpper() + t.toLower(); \
            for part in t.split(\" \") do echo! part; end \
            echo! \"نواة\".length; var n as String? = null; echo! n?.trim() ?? \"-\";";
        assert_eq!(output(source).unwrap(), "9\ntrue\nNAWA LANGnawa lang\nNawa\nlang\n4\n-\n");
    }

    #[test]
    fn string_method_errors() {
        for bad in [
            "echo! \"a\".size();",
            "echo! \"a\".contains(1);",
            "echo! \"a\".split(\"\").length;",
            "var s as String? = null; echo! s.length;",
        ] {
            assert!(output(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn array_methods() {
        let source = "var a = [3, 1, 2]; a.sort(); for x in a do echo! x; a.removeAt(0); end \
            echo! a.length; var w = [\"b\", \"a\"]; w.sort(); echo! w[0] + w[1]; \
            echo! w.contains(\"a\"); echo! w.contains(\"z\"); var last = w.removeAt(1); echo! last; \
            for i in 0..300 do var t = [\"x\", \"y\"]; for s in t do var u = \"a,b\".split(\",\"); \
              if u.length != 2 or s == \"\" then echo! \"bad\"; end end end echo! \"ok\";";
        assert_eq!(output(source).unwrap(), "1\n2\n3\n0\nab\ntrue\nfalse\nb\nok\n");
    }

    #[test]
    fn array_method_errors() {
        for bad in [
            "var a = [1]; a.removeAt(5);",
            "var a = [true]; a.sort();",
            "var a = [1]; a.contains(\"1\");",
            "class C public var a as Array of Int = [1]; end end var c = new C(); c.a.sort();",
            "class C public var a as Array of Int = [1]; end end var c = new C(); c.a.removeAt(0);",
        ] {
            assert!(output(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn math_functions() {
        let source = "echo! Math.abs(-4) + Math.min(3, 9) + Math.max(3, 9); \
            echo! Math.abs(-1.5); echo! Math.max(1.0, 2.5); echo! Math.sqrt(16.0);";
        assert_eq!(output(&format!("import Nawa.Math; {source}")).unwrap(), "16\n1.5\n2.5\n4.0\n");
    }

    #[test]
    fn math_function_errors() {
        for bad in ["echo! Math.sqrt(-1.0);", "echo! Math.sqrt(4);", "echo! Math.min(1, 2.0);",
                    "echo! Math.cube(2);"] {
            assert!(output(&format!("import Nawa.Math; {bad}")).is_err(), "{bad}");
        }
        assert!(output("echo! Math.abs(1);").is_err());
    }

    #[test]
    fn reads_lines_until_the_input_ends() {
        let source = "var line = Console.readLine(); var sum = 0; \
            while line != null do sum += Int(line) ?? 0; line = Console.readLine(); end echo! sum;";
        assert_eq!(output_with(source, "4\r\nx\n\n38").unwrap(), "42\n");
        assert_eq!(output("echo! Console.readLine() ?? \"end\";").unwrap(), "end\n");
        assert!(output("var s as String = Console.readLine();").is_err());
    }

    #[test]
    fn reads_and_writes_files() {
        let path = std::env::temp_dir().join(format!("nawa-test-{}.txt", std::process::id()));
        // "/" works on Windows too, and needs no escaping
        let path = path.display().to_string().replace('\\', "/");
        let source = format!(
            "import Nawa.File; echo! File.write(\"{path}\", \"مرحبا\\n\"); \
             echo! File.read(\"{path}\") ?? \"-\"; echo! File.read(\"{path}.no\") == null; \
             echo! File.write(\"{path}.no/x\", \"\");"
        );
        let result = output(&source);
        let _ = std::fs::remove_file(&path);
        assert_eq!(result.unwrap(), "true\nمرحبا\n\ntrue\nfalse\n");
        assert!(output("echo! File.read(\"a\") == null;").is_err());
    }

    // The main file and the modules it can import
    fn modules(main: &str, files: &[(&str, &str)]) -> Result<String, String> {
        let read = |name: &str| {
            files.iter().find(|(n, _)| *n == name)
                .map(|(n, s)| crate::loader::SourceFile { path: n.to_string(), source: s.to_string() })
                .ok_or_else(|| "no such file".to_string())
        };
        let tree = crate::loader::load("main.nw", main, &read, &mut Vec::new())?;
        let code = compile(&tree)?;
        let mut out = Vec::new();
        run(&code, &[], &mut "".as_bytes(), &mut out)?;
        String::from_utf8(out).map_err(|e| e.to_string())
    }

    #[test]
    fn imports_other_files() {
        let files = [
            ("shop/Order.nw", "import shop.Price; class Order public function total() as Int return price() * 2; end end end"),
            ("shop/Price.nw", "import shop.Order; function price() as Int return 21; end"),
        ];
        let main = "import Nawa.IO; import shop.Order; import shop.Order; \
                    function main() as Void echo! new Order().total(); end";
        assert_eq!(modules(main, &files).unwrap(), "42\n");
    }

    #[test]
    fn import_errors_name_the_file_line() {
        let missing = modules("import nothing; function main() as Void end", &[]).unwrap_err();
        assert!(missing.contains("nothing"), "{missing}");
        let files = [("bad.nw", "function f() as Int\n return \"x\";\nend")];
        let error = modules("import bad; function main() as Void end", &files).unwrap_err();
        assert!(error.starts_with("line 1000002:"), "{error}");
        let script = [("s.nw", "var x = 1;")];
        assert!(modules("import s; function main() as Void end", &script).is_err());
    }

    #[test]
    fn library_rules() {
        let native = "class C public static native function sqrt(x as Float) as Float; end end";
        assert!(output(native).unwrap_err().contains("standard library"));
        assert!(output("function f(x as Number) as Void end f(true);").is_err());
        // Without the import, the name is free
        assert_eq!(output("class Math public var n as Int = 3; end end echo! new Math().n;").unwrap(), "3\n");
    }

    #[test]
    fn extensions_add_methods() {
        let source = "extend String function longerThan(n as Int = 3) as Bool return self.length > n; end end \
            extend Array of T function first() as T? if self.length == 0 then return null; end return self[0]; end \
              function has2(x as T) as Bool return self.contains(x) and self.length >= 2; end \
              mutating function twice(x as T) as Void self.add(x); self.add(x); end end \
            extend Array of Int function sum() as Int var t = 0; for x in self do t += x; end return t; end end \
            echo! \"Nawa\".longerThan(); echo! \"Nawa\".longerThan(n = 5); \
            var a as Array of Int = []; echo! a.first() ?? -1; a.twice(4); echo! a.sum(); \
            echo! a.has2(4); echo! [\"x\"].first() ?? \"-\"; var b as Array? of Int = null; echo! b?.sum() == null;";
        assert_eq!(output(source).unwrap(), "true\nfalse\n-1\n8\ntrue\nx\ntrue\n");
    }

    #[test]
    fn extension_errors() {
        for bad in [
            "extend Array of T function wipe() as Void self.removeAt(0); end end",
            "extend Array of T function wipe() as Void self[0] = self[1]; end end",
            "extend Array of T mutating function wipe() as Void self.removeAt(0); end end \
             class C public var a as Array of Int = [1]; end end new C().a.wipe();",
            "extend String function length() as Int return 1; end end",
            "extend Int function f() as Void end end",
            "extend Array of T function f() as T return 1; end end",
        ] {
            assert!(output(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn any_and_is() {
        let source = "interface Named function name() as String; end \
            class A implements Named public function name() as String return \"a\"; end end end \
            open class B public var n as Int = 1; end end class C inherits B public var m as Int = 2; end end \
            function show(x as Any?) as Void \
              if x == null then echo! \"null\"; return; end \
              if x is Int then echo! x + 1; return; end \
              if x is String then echo! x.length; return; end \
              if x is Named then echo! x.name(); return; end \
              if x is C then echo! x.m; return; end \
              if x is B then echo! x.n; return; end echo! \"other\"; end \
            show(1); show(\"abc\"); show(new A()); show(new C()); show(new B()); show(2.5); show(null); \
            var v as Any = 5; echo! v; echo! v == 5; echo! v == \"5\"; \
            if v is Int and v > 3 then v += 1; echo! v * 2; v = \"s\"; echo! v; end";
        assert_eq!(output(source).unwrap(), "2\n3\na\n2\n1\nother\nnull\n5\ntrue\nfalse\n12\ns\n");
    }

    #[test]
    fn any_errors() {
        for bad in [
            "var v as Any = null;",
            "var v as Any = 1; var n as Int = v;",
            "var v as Any = 1; echo! v + 1;",
            "var v as Any = \"a\"; echo! v.length;",
            "var n = 1; echo! n is Int;",
            "var v as Any = 1; echo! v is Any;",
            "var v as Any = 1; if v is Int then v = \"x\"; echo! v + 1; end",
            "var v as Any = 1; if v is Int or true then echo! v + 1; end",
            "var v as Any = 1; if v is Int then end echo! v + 1;",
        ] {
            assert!(output(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn lists_hold_mixed_values() {
        let source = "function depth(x as Any?) as Int if x is List then var d = 0; \
              for item in x do var n = depth(item); if n > d then d = n; end end return d + 1; end \
              return 0; end \
            var items as List = [1, \"two\", true, null, [3, [4.5, []]]]; \
            echo! items.length; echo! depth(items); items.add('c'); items[0] = 10; \
            var x = items[0]; if x is Int then echo! x + 1; end \
            for item in items do if not (item is List) then echo! item; end end \
            echo! items.contains(\"two\"); echo! items.removeAt(1); \
            var inner = items[3]; if inner is List then echo! inner.length; end \
            var a = [1]; var any as Any = a; echo! any is List; \
            for i in 0..300 do var t as List = [[i], \"s\"]; if t.length != 2 then echo! \"bad\"; end end";
        assert_eq!(output(source).unwrap(),
            "5\n4\n11\n10\ntwo\ntrue\nnull\nc\ntrue\ntwo\n2\nfalse\n");
    }

    #[test]
    fn list_errors() {
        for bad in [
            "var l as List = [1]; echo! l[0] + 1;",
            "var l as List = [1]; var n as Int = l[0];",
            "var l as List = [1]; l[0] += 1;",
            "var l as List = [[1]]; echo! l[0].length;",
            "var a = [1]; var l as List = a;",
            "var l as List = [1]; var a as Array of Int = l;",
            "var l as List = [1]; l.sort();",
            "var l as List = [1]; echo! l[5];",
            "class C public var l as List = []; end end var c = new C(); c.l.add(1);",
        ] {
            assert!(output(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn tuples_group_values() {
        let source = "function span(a as Array of Int) as Tuple of (Int, Int) return (a[0], a[a.length - 1]); end \
            var (low, high) = span([3, 5, 9]); echo! low + high; \
            var p = (\"Ahmed\", 40); echo! p[0].length; echo! p[1] + 1; \
            var t as Tuple of (String?, List, Any) = (null, [1, \"a\"], 2.5); echo! t[0] ?? \"none\"; echo! t[1].length; \
            var many as Array of Tuple of (Int, String) = [(1, \"a\"), (2, \"b\")]; \
            for row in many do var (n, s) = row; echo! \"${n}${s}\"; end";
        assert_eq!(output(source).unwrap(), "12\n5\n41\nnone\n2\n1a\n2b\n");
    }

    #[test]
    fn tuple_errors() {
        for bad in [
            "var p = (1, \"a\"); p[0] = 2;",
            "var p = (1, \"a\"); p[0] += 2;",
            "var p = (1, \"a\"); echo! p[2];",
            "var p = (1, \"a\"); var i = 0; echo! p[i];",
            "var p = (1, \"a\"); var (a) = p;",
            "var (a, b) = 5;",
            "var p as Tuple of (Int, Int) = (1, \"a\");",
            "var p as Tuple of (Int) = (1, 2);",
            "var p = (1, null);",
            "var p = (1, function(x as Int) => x); echo! p;",
        ] {
            assert!(output(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn records_compare_and_print_by_value() {
        let source = "record Point(x as Int, y as Int = 0); \
            record Line(a as Point, b as Point) invariant self.a != self.b \
              function width() as Int return self.b.x - self.a.x; end end \
            var p = new Point(1); var q = new Point(1, 0); \
            echo! p == q; echo! p != new Point(2); echo! p; echo! \"at ${q.x}\"; \
            var l = new Line(p, new Point(4)); echo! l.width(); echo! l; \
            var all = [p]; echo! all.contains(q);";
        assert_eq!(output(source).unwrap(), "true\ntrue\nPoint(x: 1, y: 0)\nat 1\n3\n\
            Line(a: Point(x: 1, y: 0), b: Point(x: 4, y: 0))\ntrue\n");
    }

    #[test]
    fn records_cannot_change() {
        for bad in [
            "record P(x as Int); var p = new P(1); p.x = 2;",
            "record P(x as Int) function f() as Void self.x = 2; end end",
            "record P(x as Int); class C inherits P end",
        ] {
            assert!(output(bad).is_err(), "{bad}");
        }
        let broken = "record P(x as Int) invariant self.x > 0 end var p = new P(0);";
        assert!(output(broken).unwrap_err().contains("invariant"));
    }

    #[test]
    fn maps_hold_keys_and_values() {
        let source = "var ages as Map of (String, Int) = [:]; ages[\"a\"] = 1; ages[\"b\"] = 2; ages[\"c\"] = 3; \
            ages[\"a\"] = 10; echo! ages[\"a\"] ?? 0; echo! ages[\"z\"] ?? -1; echo! ages.has(\"b\"); \
            echo! ages.remove(\"b\"); echo! ages.remove(\"b\"); echo! ages.length; \
            for k in ages.keys() do echo! \"${k}=${ages[k] ?? 0}\"; end \
            var m = [1: \"one\", 2: \"two\"]; var any as Any = m; echo! any; \
            for i in 0..300 do var t = [i: [i]]; if t.values().length != 1 then echo! \"bad\"; end end";
        assert_eq!(output(source).unwrap(),
            "10\n-1\ntrue\ntrue\nfalse\n2\na=10\nc=3\n[1: one, 2: two]\n");
    }

    #[test]
    fn map_errors() {
        for bad in [
            "var m = [\"a\": 1]; var n as Int = m[\"a\"];",
            "var m = [\"a\": 1]; m[1] = 2;",
            "var m = [\"a\": 1]; m[\"a\"] += 1;",
            "var m = [:];",
            "var m as Map of (Float, Int) = [:]; m[0.0 / 0.0] = 1;",
            "var m = [1.5: 1]; echo! m.has(0.0 / 0.0);",
            "var m = [\"a\": 1, \"b\": \"c\"];",
            "var m = [\"a\": 1]; for x in m do end",
            "class C public var m as Map of (Int, Int) = [:]; end end var c = new C(); c.m[1] = 1;",
        ] {
            assert!(output(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn generic_classes_and_functions() {
        let source = "class Stack of T private var items as Array of T = []; end public \
              function push(x as T) as Void self.items.add(x); end \
              function pop() as T? if self.items.length == 0 then return null; end \
                return self.items.removeAt(self.items.length - 1); end end end \
            record Pair of (K, V)(key as K, value as V); \
            function first of T(items as Array of T) as T? if items.length == 0 then return null; end return items[0]; end \
            function pair of (A, B)(a as A, b as B) as Tuple of (A, B) return (a, b); end \
            var s = new Stack of Int(); s.push(1); s.push(2); echo! s.pop() ?? 0; \
            var t as Stack of String = new Stack of String(); t.push(\"x\"); echo! t.pop() ?? \"\"; \
            var p = new Pair of (String, Int)(\"a\", 1); echo! p; echo! p == new Pair of (String, Int)(\"a\", 1); \
            var n = first([5, 6]); if n != null then echo! n + 1; end \
            var (a, b) = pair(\"q\", 2.5); echo! a.length; echo! b + 0.5;";
        assert_eq!(output(source).unwrap(),
            "2\nx\nPair of (String, Int)(key: a, value: 1)\ntrue\n6\n1\n3.0\n");
    }

    #[test]
    fn generic_errors() {
        const BOX: &str = "record Box of T(value as T); ";
        for bad in [
            "var b = new Box of Int(\"a\");",
            "var b = new Box(1);",
            "var b as Box = null;",
            "var b as Box of Int = new Box of String(\"a\");",
            "var b = new Box of (Int, Int)(1);",
            "function f of T(a as T, b as T) as T return a; end echo! f(1, \"b\");",
            "function f of T() as T? return null; end echo! f();",
            "function f of T(a as T) as Int return a + 1; end",
            "function f of T(a as T) as Box of T return new Box of T(a); end var b = f(1);",
        ] {
            assert!(output(&format!("{BOX}{bad}")).is_err(), "{bad}");
        }
    }

    #[test]
    fn functions_are_values() {
        let source = "function double(x as Int) as Int return x * 2; end \
            function apply(a as Array of Int, f as function(Int) as Int) as Array of Int \
              var out as Array of Int = []; for x in a do out.add(f(x)); end return out; end \
            function map of (A, B)(a as Array of A, f as function(A) as B) as Array of B \
              var out as Array of B = []; for x in a do out.add(f(x)); end return out; end \
            function adder(n as Int) as function(Int) as Int return function(x as Int) => x + n; end \
            class C private var k as Int = 5; end public var op as function(Int) as Int = double; \
              function all(a as Array of Int) as Array of Int return apply(a, function(x as Int) => x + self.k); end end end \
            var r = apply([1, 2], double); echo! r[0] + r[1]; echo! adder(10)(1); \
            var k = 3; var f = function(x as Int) => x * k; k = 100; echo! f(2); \
            var s = map([1, 2], function(x as Int) => \"n${x}\"); echo! s[1]; \
            var c = new C(); echo! c.all([1])[0]; echo! c.op(4); \
            var say = function(t as String) as Void echo! t; end; say(\"hi\"); \
            var ops = [\"d\": double]; var g = ops[\"d\"]; if g != null then echo! g(21); end \
            var nested = function(a as Int) => function(b as Int) => a + b + k; echo! nested(1)(2); \
            for i in 0..300 do var h = adder(i); if h(1) != i + 1 then echo! \"bad\"; end end";
        assert_eq!(output(source).unwrap(), "6\n11\n6\nn2\n6\n8\nhi\n42\n103\n");
    }

    #[test]
    fn function_value_errors() {
        for bad in [
            "var f = function(x as Int) => x; echo! f(\"a\");",
            "var f = function(x as Int) => x; echo! f();",
            "var n = 1; var f = function() as Void n = 2; end;",
            "var n = 1; echo! n();",
            "function f of T(a as T) as T return a; end var g = f;",
            "var f as function(Int) as Int? = null; var g as function(Int) as Int = function(x as Int) => x; g = f;",
            "class C private var k as Int = 0; end public function f() as Void var g = function() as Void self.k = 1; end; end end end",
        ] {
            assert!(output(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn match_with_lists_and_guards() {
        let source = "function name(n as Int, vip as Bool) as String return match n \
              case 1, 3, 5 when vip => \"vip odd\"; case 1, 3, 5 => \"odd\"; \
              case 0, 10..20, 30 => \"range\"; else => \"other\"; end; end \
            echo! name(3, true); echo! name(5, false); echo! name(0, false); echo! name(15, false); \
            echo! name(30, false); echo! name(7, true);";
        assert_eq!(output(source).unwrap(), "vip odd\nodd\nrange\nrange\nrange\nother\n");
        assert!(output("var b = true; echo! match b case true when b => 1; case false => 2; end;").is_err());
        assert!(output("echo! match 1 case 1, 1 => 1; else => 2; end;").is_err());
        assert!(output("echo! match 1 case 1 when 5 => 1; else => 2; end;").is_err());
    }

    #[test]
    fn errors_are_thrown_and_caught() {
        let source = "class NotFound inherits Error public function NotFound(m as String) as Self super(m); end end end \
            function find(n as Int) as Int throws if n == 0 then throw new NotFound(\"zero\"); end \
              if n < 0 then throw new Error(\"negative\"); end return n; end \
            function safe(n as Int) as String \
              try return \"got ${find(n)}\"; catch e as NotFound return \"missing ${e.message}\"; \
              catch e as Error return e.message; end end \
            echo! safe(1); echo! safe(0); echo! safe(-1); \
            for i in 0..4 do try try if i == 2 then continue; end if i == 3 then break; end \
              echo! find(i); catch e as NotFound echo! \"inner\"; end \
              catch e as Error echo! \"outer\"; end end \
            try try echo! find(-1); catch e as NotFound end catch e as Error echo! \"passed on\"; end";
        assert_eq!(output(source).unwrap(),
            "got 1\nmissing zero\nnegative\ninner\n1\npassed on\n");
    }

    #[test]
    fn errors_must_be_handled() {
        const F: &str = "function f() as Int throws throw new Error(\"boom\"); end ";
        for bad in [
            "function g() as Int return f(); end",
            "function g() as Void throw new Error(\"x\"); end",
            "var h = f;",
            "var h = function() => f();",
            "function g() as Void try echo! 1; catch e as Int end end",
            "open class A public open function m() as Void end end end class B inherits A public override function m() as Void throws end end end",
            "interface I function m() as Void; end class C implements I public function m() as Void throws end end end",
        ] {
            assert!(output(&format!("{F}{bad}")).is_err(), "{bad}");
        }
        assert!(output(&format!("{F}echo! f();")).unwrap_err().contains("uncaught Error: boom"));
    }

    #[test]
    fn test_blocks_pass_and_fail() {
        let source = "class C public static var n as Int = 2; static function set() as Void C.n = 5; end end end \
            test \"good\" assert C.n == 2; assert C.n > 1; C.set(); end \
            test \"fresh\" assert C.n == 2; end \
            test \"bad\" assert 1 + 1 == 3; end";
        let tokens = Lexer::new(source).tokenize().unwrap();
        let tree = Parser::new(tokens).parse_program().unwrap();
        let code = compile(&tree).unwrap();
        let results: Vec<Result<(), String>> = code.tests.iter()
            .map(|(_, entry)| run_test(&code, *entry, &mut "".as_bytes(), &mut Vec::new()))
            .collect();
        assert!(results[0].is_ok() && results[1].is_ok());
        assert!(results[2].clone().unwrap_err().contains("left is 2, right is 3"));
    }

    const SAFE: &str = "class Box invariant self.size >= 0 \
        private var size as Int = 0; end \
        public \
          function add(n as Int) as Void throws \
            self.size += n; \
            if n < -10 then self.size = 0; end \
            if n < 0 then throw new Error(\"no\"); end \
          end \
          function count() as Int return self.size; end \
          function safe() as Int self.size = -1; \
            try self.add(-1); catch e as Error self.size = 5; end return self.size; end \
        end end ";

    #[test]
    fn invariants_are_checked_when_an_error_leaves_a_method() {
        let try_add = |n: i32| format!("{SAFE} var b = new Box(); \
            try b.add({n}); catch e as Error echo! e.message; end echo! b.count();");
        // The object is fine again before the throw: the error is caught as usual
        assert_eq!(output(&try_add(-20)).unwrap(), "no\n0\n");
        let error = output(&try_add(-1)).unwrap_err();
        assert!(error.contains("invariant") && !error.contains("uncaught"), "{error}");
        // Inside the object nothing is checked, so it can repair itself
        assert_eq!(output(&format!("{SAFE} echo! new Box().safe();")).unwrap(), "5\n");
    }

    #[test]
    fn an_uncaught_error_keeps_its_whole_stack_trace() {
        let source = "function deep() as Void throws throw new Error(\"x\"); end \
            class A public function go() as Void throws deep(); end end end \
            new A().go();";
        let error = output(source).unwrap_err();
        assert!(error.contains("deep") && error.contains("go"), "{error}");
    }

    #[test]
    fn deferred_code_runs_on_every_way_out() {
        let source = "function f(n as Int) as Int defer echo! \"last\"; defer echo! \"first\"; \
            if n > 0 then return n; end return 0; end echo! f(1); echo! f(0);";
        assert_eq!(output(source).unwrap(), "first\nlast\n1\nfirst\nlast\n0\n");
        // Waiting inside another deferred block, and in a loop that is left
        let source = "var i = 0; while i < 5 do i += 1; defer echo! i; \
            if i == 2 then break; end end";
        assert_eq!(output(source).unwrap(), "1\n2\n");
        // A runtime error stops the program there
        let source = "function f(d as Int) as Void defer echo! \"no\"; echo! 1 / d; end f(0);";
        assert!(output(source).unwrap_err().contains("division by zero"));
    }

    #[test]
    fn what_deferred_code_cannot_do() {
        let refused = |source: &str, why: &str| {
            let error = output(source).unwrap_err();
            assert!(error.contains(why), "{source}: {error}");
        };
        let boom = "function boom() as Void throws throw new Error(\"x\"); end ";
        refused(&format!("{boom} function f() as Void throws\n defer boom(); end"), "in 'defer'");
        refused("function f() as Void defer return; end", "expected");
        refused("function f() as Void defer missing(); end", "in 'defer'");
        // It runs later, when the variable may be null again
        refused(
            "function f() as Void var a as String? = \"x\"; \
             if a != null then defer echo! a.length; a = null; end end",
            "null",
        );
    }

    #[test]
    fn defer_and_memory_are_still_names() {
        let source = "var defer = 1; defer = 2; defer += 1; echo! defer;";
        assert_eq!(output(source).unwrap(), "3\n");
        let source = "class Memory public static function collect() as Int return 7; end end end \
            echo! Memory.collect();";
        assert_eq!(output(source).unwrap(), "7\n");
        let source = "var a = [\"x\" + \"y\"]; Memory.collect(); echo! a;";
        assert_eq!(output(source).unwrap(), "[xy]\n");
    }

    #[test]
    fn interfaces_inherit_and_have_bodies() {
        let source = "interface A function a() as String; function twice() as String \
            return self.a() + self.a(); end end \
            interface B inherits A function b() as Int \n return self.twice().length; end end \
            class C implements B public function a() as String return \"xy\"; end end end \
            var c = new C(); echo! c.b(); var a as A = c; var b as B = c; a = b; echo! a.twice();";
        assert_eq!(output(source).unwrap(), "4\nxyxy\n");
        // A body may throw, and a generic class gets it too
        let source = "interface F function go() as Void throws throw new Error(\"gone\"); end end \
            class Box of T implements F public var item as T? = null; end end \
            try new Box of Int().go(); catch e as Error echo! e.message; end";
        assert_eq!(output(source).unwrap(), "gone\n");
    }

    #[test]
    fn enums_carry_data_and_match_takes_them_apart() {
        let shape = "enum S define C(r as Int); define R(w as Int, h as Int); define E; \
            function size() as Int return match self case C(r) => r; case R(w, h) => w * h; \
            case E => 0; end; end end ";
        let source = format!("{shape} var all = [S.C(2), S.R(3, 4), S.E]; \
            for s in all do echo! s.size(); match s case R(w, _) when w > 1 then echo! w; \
            case S.C then echo! s; else end end");
        assert_eq!(output(&source).unwrap(), "2\nS.C(r: 2)\n12\n3\n0\n");
        // A generic enum, and a statement "match" on other values
        let source = "enum L of T define Nil; define Cons(head as T, tail as L of T); end \
            function sum(l as L of Int) as Int match l case Nil then return 0; \
            case Cons(h, t) then return h + sum(t); end end \
            var n = sum(L.Cons(1, L.Cons(2, L.Nil))); \
            match n case 1, 2 then echo! \"small\"; case 3..5 then echo! \"middle\"; else echo! n; end";
        assert_eq!(output(source).unwrap(), "middle\n");
    }

    #[test]
    fn a_result_keeps_what_a_call_gave_or_threw() {
        let half = "function half(n as Int) as Int throws if n % 2 != 0 then \
            throw new Error(\"odd\"); end return n / 2; end ";
        let source = format!("{half} for n in [8, 7] do var r as Result of Int = try half(n); \
            match r case Ok(v) then echo! v; case Err(e) then echo! e.message; end \
            echo! r.getOr(0); echo! r.isOk(); end");
        assert_eq!(output(&source).unwrap(), "4\n4\ntrue\nodd\n0\nfalse\n");
        let source = format!("{half} var r as Result of Int = try half(3); \
            try echo! r.get(); catch e as Error echo! e.message; end");
        assert_eq!(output(&source).unwrap(), "odd\n");
        // A program's own "Result" wins
        let source = "class Result public var value as Int = 3; end end echo! new Result().value;";
        assert_eq!(output(source).unwrap(), "3\n");
    }

    #[test]
    fn what_enums_and_try_refuse() {
        let refused = |body: &str, why: &str| {
            let source = format!("enum C define A; define B(x as Int); end \
                function t() as Int throws return 1; end {body}");
            let error = output(&source).unwrap_err();
            assert!(error.contains(why), "{body}: {error}");
        };
        refused("var c as C = C.A; match c case A then end", "misses C.B");
        refused("var c as C = C.B(\"s\");", "expected Int, found String");
        refused("var c as C = C.B;", "missing argument 'x'");
        refused("var c as C = C.A; match c case A, B(x) then end", "stands alone");
        refused("var c as C = C.A; match c case A then case A then else end", "written twice");
        refused("var r = try t();", "write the type");
        refused("var x as Int = try t();", "write that type");
        refused("var r as Result of String = try t();", "expected String, found Int");
        refused("echo! Result.Ok(1);", "which 'Result' is this");
    }

    #[test]
    fn methods_and_functions_may_be_generic() {
        let source = "class S public var n as Int = 2; \
            function with of U(f as function(Int) as U) as U return f(self.n); end \
            static function twice of T(v as T) as Array of T return [v, v]; end end end \
            echo! new S().with(function(x as Int) => x * 10); \
            echo! new S().with(function(x as Int) => \"n${x}\"); echo! S.twice(\"a\");";
        assert_eq!(output(source).unwrap(), "20\nn2\n[a, a]\n");
        // A generic function that makes a generic class is told its types
        let source = "class Box of T public var item as T? = null; end end \
            function make of T(v as T) as Box of T var b = new Box of T(); return b; end \
            function two of T(v as T) as Box of T return make of T(v); end \
            echo! two of Int(1).item ?? 7;";
        assert_eq!(output(source).unwrap(), "7\n");
        let refused = |source: &str, why: &str| {
            let error = output(source).unwrap_err();
            assert!(error.contains(why), "{source}: {error}");
        };
        let make = "class Box of T public var item as T? = null; end end \
            function make of T(v as T) as Box of T return new Box of T(); end ";
        refused(&format!("{make} var b = make(1);"), "write the types: make of");
        refused(&format!("{make} var b = make of (Int, Int)(1);"), "takes 1 type");
        refused("var x = nothing of Int(1);", "not a generic function");
        refused("class C public open function f of T(v as T) as T return v; end end end", "cannot be 'open'");
    }

    #[test]
    fn an_import_with_as_keeps_names_apart() {
        use crate::loader::{load, SourceFile};
        let module = "const n = 3; class Item end function total() as Int return n; end";
        let run = |main: &str| {
            let read = |path: &str| {
                Ok(SourceFile { path: path.into(), source: module.into() })
            };
            load("main.nw", main, &read, &mut Vec::new())
        };
        let apart = run("import a.B as b; function total() as Int return 1; end \
            function main() as Void var i as b.Item = new b.Item(); var x = total() + b.total(); end");
        let names: Vec<String> = apart.unwrap().functions.iter().map(|f| f.name.clone()).collect();
        assert!(names.contains(&"a.B.total".to_string()), "{names:?}");
        // Without "as" anywhere the names are shared, and clash as before
        let shared = run("import a.B; import a.B as b; function main() as Void end").unwrap();
        assert!(shared.functions.iter().any(|f| f.name == "total"));
        let error = run("import a.B as b; function main() as Void b.nothing(); end").unwrap_err();
        assert!(error.contains("module 'a.B' has no 'nothing'"), "{error}");
    }

    #[test]
    fn another_program_can_be_run() {
        let (program, args) = if cfg!(windows) {
            ("cmd", r#"["/C", "echo out& exit 3"]"#)
        } else {
            ("sh", r#"["-c", "echo out; exit 3"]"#)
        };
        let source = format!("import Nawa.Process; var made = Process.run(\"{program}\", {args}); \
            if made != null then echo! made.code; echo! made.output.trim(); end");
        assert_eq!(output(&source).unwrap(), "3\nout\n");
    }

    #[test]
    fn a_struct_is_copied_and_a_constant_stays() {
        let p = "struct P(x as Int, y as Int); struct W(p as P); ";
        let source = format!("{p} var a = new P(1, 2); var b = a; b.x = 9; b.y += 1; echo! a; echo! b;");
        assert_eq!(output(&source).unwrap(), "P(x: 1, y: 2)\nP(x: 9, y: 3)\n");
        for (body, why) in [
            ("const c = new P(1, 2); c.x = 2;", "a constant cannot be changed"),
            ("const n = 1; n = 2;", "a constant cannot be changed"),
            ("var w = new W(new P(1, 2)); w.p.x = 2;", "through a variable"),
            ("var all = [new P(1, 2)]; all[0].x = 2;", "through a variable"),
            ("var a = new P(1, 2); a.z = 2;", "no field 'z'"),
        ] {
            let source = format!("{p} function main() as Void {body} end");
            let error = output(&source).unwrap_err();
            assert!(error.contains(why), "{body}: {error}");
        }
        let source = "struct Q(x as Int) function bump() as Void self.x = 1; end end";
        assert!(output(source).unwrap_err().contains("cannot change its struct"));
    }

    #[test]
    fn what_interfaces_and_abstract_classes_refuse() {
        let refused = |source: &str, why: &str| {
            let error = output(source).unwrap_err();
            assert!(error.contains(why), "{source}: {error}");
        };
        let two = "interface A function f() as Int return 1; end end \
                   interface B function f() as Int return 2; end end ";
        refused(&format!("{two} class C implements A, B end"), "from two interfaces");
        refused(&format!("{two} interface D inherits A, B end"), "declare it in 'D'");
        refused("interface A inherits B end interface B inherits A end", "inherits from itself");
        // A body sees only what the interface has
        refused(
            "interface A function f() as Int return self.hidden; end end \
             class C implements A public var hidden as Int = 1; end end",
            "hidden",
        );
        let shape = "abstract class S public abstract function area() as Int; end end ";
        refused(&format!("{shape} echo! new S().area();"), "is abstract");
        refused(&format!("{shape} class Q inherits S end"), "needs 'override function area'");
        refused(
            &format!("{shape} class Q inherits S public override function area() as Int \
                return super.area(); end end end"),
            "is abstract in the parent",
        );
        refused("class C public abstract function f() as Int; end end", "abstract class");
        // The contract of the interface holds in every class
        refused(
            "interface P function f(n as Int) as Int requires n > 0; end \
             class C implements P public function f(n as Int) as Int return n; end end end \
             echo! new C().f(0);",
            "'requires' contract failed in 'C.f'",
        );
        let source = "var abstract = 1; echo! abstract;";
        assert_eq!(output(source).unwrap(), "1\n");
    }

    // Every "nawa" block of the guide runs, and prints what the guide says it does
    #[test]
    fn the_guide_examples_work() {
        assert!(examples_run(include_str!("../docs/ar/GUIDE.md")) > 15);
    }

    // The catalogue of docs/ar: the same rule as the guide
    #[test]
    fn the_catalogue_examples_work() {
        assert!(examples_run(include_str!("../docs/ar/3-features.md")) >= 12);
    }

    #[test]
    fn the_semantics_examples_hold() {
        assert!(examples_run(include_str!("../docs/ar/SEMANTICS.md")) >= 8);
    }

    // Runs each program in a document and compares what the document says
    fn examples_run(document: &str) -> usize {
        let guide = document.replace("\r\n", "\n");
        let mut blocks = guide.split("\n```").skip(1).step_by(2)
            .map(|b| b.split_once('\n').unwrap_or((b, "")));
        let mut count = 0;
        while let Some((kind, source)) = blocks.next() {
            assert_eq!(kind, "nawa", "expected a program, found {kind}: {source}");
            let read = |_: &str| Err("no files here".to_string());
            let tree = crate::loader::load("guide.nw", source, &read, &mut Vec::new()).unwrap();
            let (kind, expected) = blocks.next().expect("a result after each program");
            let code = compile(&tree).unwrap_or_else(|e| panic!("{e}\n{source}"));
            let mut out = Vec::new();
            let result = run(&code, &[], &mut "".as_bytes(), &mut out);
            match kind {
                "text" => {
                    result.unwrap_or_else(|e| panic!("{e}\n{source}"));
                    let out = String::from_utf8(out).unwrap();
                    assert_eq!(out.trim_end(), expected, "{source}");
                }
                "error" => assert!(result.unwrap_err().contains(expected), "{source}"),
                other => panic!("unknown result kind {other}"),
            }
            for (name, entry) in &code.tests {
                run_test(&code, *entry, &mut "".as_bytes(), &mut Vec::new())
                    .unwrap_or_else(|e| panic!("test {name}: {e}"));
            }
            count += 1;
        }
        count
    }

    const SHOP: &str = "open class Stock inherits Error public function Stock() as Self super(\"stock\"); end end end \
        class Low inherits Stock public function Low() as Self super(); end end end \
        class Other inherits Error public function Other() as Self super(\"other\"); end end end \
        function take() as Void throws Stock throw new Low(); end ";

    #[test]
    fn throws_names_the_errors() {
        // Catching the declared kind is enough, and so is declaring it
        for fine in [
            "try take(); catch e as Stock echo! e.message; end",
            "function f() as Void throws Stock take(); end try f(); catch e as Stock echo! e.message; end",
            "function f() as Void throws Other, Stock take(); throw new Other(); end \
             try f(); catch e as Stock echo! e.message; catch e as Other echo! 2; end",
        ] {
            assert_eq!(output(&format!("{SHOP}{fine}")).unwrap(), "stock\n", "{fine}");
        }
        for (bad, wanted) in [
            ("function f() as Void try take(); catch e as Low end end", "can throw Stock"),
            ("function f() as Void throws Low take(); end", "can throw Stock"),
            ("function f() as Void throws Stock throw new Other(); end", "can throw Other"),
            ("function f() as Void throws Nothing end", "is not an Error"),
            ("interface I function g() as Void throws Low; end \
              class C implements I public function g() as Void throws Stock take(); end end end",
             "does not declare it"),
            ("open class A public open function g() as Void throws Low end end end \
              class B inherits A public override function g() as Void throws Stock end end end",
             "the method it overrides does not"),
            ("open class A public function A() as Self throws Stock take(); end end end \
              class B inherits A end", "needs a constructor"),
        ] {
            let error = output(&format!("{SHOP}{bad}")).expect_err(bad);
            assert!(error.contains(wanted), "{bad}: {error}");
        }
    }

    #[test]
    fn an_enum_is_made_from_its_value() {
        let source = "enum Kind as String define In as \"in\"; define Out as \"out\"; end \
            enum Size as Int define S as 1; define L as 9; end \
            for text in [\"out\", \"up\"] do var k = Kind.from(text); \
              if k == null then echo! \"no\"; else echo! k == Kind.Out; end end \
            echo! Size.from(4 + 5) ?? Size.S;";
        assert_eq!(output(source).unwrap(), "true\nno\n9\n");
        let kind = "enum Kind as String define In as \"in\"; end ";
        for bad in ["echo! Kind.from(1);", "var k as Kind = Kind.from(\"in\");", "Kind.from();"] {
            assert!(output(&format!("{kind}{bad}")).is_err(), "{bad}");
        }
    }

    #[test]
    fn else_if_is_one_chain_only_on_one_line() {
        // On two lines the "if" is inside the "else" block and has its own "end"
        let source = "function f(n as Int) as Void\n if n > 0 then\n echo! 1;\n else\n // why\n if n < 0 then\n echo! 2;\n end\n echo! 3;\n end\nend\nf(0); f(-1); f(5);";
        assert_eq!(output(source).unwrap(), "3\n2\n3\n1\n");
        // On one line it is a chain with one "end"
        let chain = "if false then\n else if true then\n echo! 1;\n else\n echo! 2;\n end";
        assert_eq!(output(chain).unwrap(), "1\n");
        // Code that relied on the old rule is told what to change
        let error = output("if false then\n else\n if true then\n echo! 1;\n end").unwrap_err();
        assert!(error.contains("the 'if' on line 3, after 'else', has its own 'end'"), "{error}");
        let error = output("if true then else if false then").unwrap_err();
        assert!(!error.contains("note"), "{error}");
    }

    // Programs written for older versions keep printing what they printed.
    // NAWA_BLESS=1 writes a missing ".out" file.
    #[test]
    fn old_programs_still_work() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/compat");
        let mut count = 0;
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().map_or(true, |e| e != "nw") {
                continue;
            }
            let source = std::fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
            let read = |_: &str| Err("no files here".to_string());
            let found = {
                let mut out = Vec::new();
                let result = crate::loader::load("compat.nw", &source, &read, &mut Vec::new())
                    .and_then(|tree| compile(&tree))
                    .and_then(|code| run(&code, &[], &mut "".as_bytes(), &mut out));
                let mut found = String::from_utf8(out).unwrap();
                if let Err(error) = result {
                    // Only the first line: the list of calls may grow
                    found.push_str(&format!("error: {}\n", error.lines().next().unwrap_or("")));
                }
                found
            };
            let expected = path.with_extension("out");
            if !expected.exists() && std::env::var_os("NAWA_BLESS").is_some() {
                std::fs::write(&expected, &found).unwrap();
            }
            let wanted = std::fs::read_to_string(&expected)
                .unwrap_or_else(|_| panic!("no {}", expected.display()))
                .replace("\r\n", "\n");
            assert_eq!(found, wanted, "{}", path.display());
            count += 1;
        }
        assert!(count > 10);
    }

    #[test]
    fn a_program_method_wins_over_the_library_one() {
        let source = "extend String function trim() as String return \"mine\"; end end \
            extend Array of Int function add(item as Int) as String return \"my add\"; end end \
            echo! \" a \".trim(); echo! [1].add(2); var t = [\"x\"]; t.add(\"y\"); echo! t.length;";
        assert_eq!(output(source).unwrap(), "mine\nmy add\n2\n");
        let twice = "extend String function f() as Int return 1; end end \
            extend String function f() as Int return 2; end end ";
        assert!(output(twice).unwrap_err().contains("already added"));
    }

    #[test]
    fn bit_operators_and_powers() {
        assert_eq!(output("echo! 6 & 3; echo! 6 | 3; echo! 6 ^ 3; echo! ~0; echo! 1 << 4; echo! -16 >> 2;").unwrap(),
                   "2\n7\n5\n-1\n16\n-4\n");
        assert_eq!(output("echo! 2 ** 10; echo! 2 ** 3 ** 2; echo! -2 ** 2; echo! 0 ** 0; echo! 2.0 ** 0.5 > 1.4;").unwrap(),
                   "1024\n512\n-4\n1\ntrue\n");
        assert_eq!(output("echo! 5 & 1 == 1; echo! 1 | 2 << 2; var x = 1; x <<= 4; x |= 3; x &= 18; x ^= 1; x >>= 1; x **= 3; echo! x;").unwrap(),
                   "true\n9\n729\n");
        for bad in ["echo! 1 << 64;", "echo! 1 >> -1;", "echo! 2 ** -1;", "echo! 2 ** 63;",
                    "echo! 1.0 & 2.0;", "echo! true | false;", "echo! 2 ** 2.0;", "echo! ~1.5;"] {
            assert!(output(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn characters_of_a_string() {
        let source = "var s = \"نوى!\"; echo! s[0]; echo! s[3]; for c in s do echo! c; end \
            for c in \"\" do echo! c; end echo! s[1] == 'و';";
        assert_eq!(output(source).unwrap(), "ن\n!\nن\nو\nى\n!\ntrue\n");
        for bad in ["echo! \"ab\"[2];", "echo! \"ab\"[-1];", "var s = \"ab\"; s[0] = 'x';"] {
            assert!(output(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn slices_are_copies() {
        let source = "var a = [1, 2, 3, 4]; var b = a[1..2]; b.add(9); echo! b.length; echo! b[0]; echo! a.length; \
            echo! a[0..<0].length; echo! a[4..<4].length; echo! a[0..3].length; echo! \"Nawa\"[1..3]; echo! \"نوى\"[0..<2]; \
            var l as List = [1, \"a\"]; echo! l[1..1].length; \
            var keep as Array of Array of Int = []; for i in 0..3000 do keep.add([i, i + 1][0..1]); end echo! keep[3000][1];";
        assert_eq!(output(source).unwrap(), "3\n2\n4\n0\n0\n4\nawa\nنو\n1\n3001\n");
        for bad in ["echo! [1, 2][0..2].length;", "echo! [1, 2][-1..0].length;", "echo! [1, 2][2..0].length;",
                    "echo! \"ab\"[3..<3];", "var a = [1]; a[0..0] = [2];", "echo! 5[0..1];"] {
            assert!(output(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn multi_line_strings_are_interpolated() {
        let source = "var n = 2;\nvar s = \"\"\"\n  n is ${n}\n  done\n  \"\"\";\necho! s;";
        assert_eq!(output(source).unwrap(), "n is 2\ndone\n");
    }

    #[test]
    fn more_string_methods() {
        let source = "var s = \"نوى lang\"; echo! s.indexOf(\"l\") ?? -1; echo! s.indexOf(\"z\") == null; echo! s.indexOf(\"\") ?? -1; \
            echo! s.startsWith(\"نو\"); echo! s.endsWith(\"x\"); echo! s.replace(\"a\", \"aa\"); echo! \"ab\".repeat(3); echo! \"x\".repeat(0).length; \
            echo! \"7\".padLeft(3, '0'); echo! \"a\".padRight(3) + \"|\"; echo! \"abc\".padLeft(2); echo! [\"a\", \"b\"].join(\", \"); \
            echo! 2.5.toFixed(2); echo! 2.675.toFixed(2);";
        assert_eq!(output(source).unwrap(),
                   "4\ntrue\n0\ntrue\nfalse\nنوى laang\nababab\n0\n007\na  |\nabc\na, b\n2.50\n2.67\n");
        for bad in ["echo! \"a\".replace(\"\", \"b\");", "echo! \"a\".repeat(-1);",
                    "echo! \"ab\".repeat(100000000);", "echo! 1.0.toFixed(18);", "echo! \"a\".padLeft(999999999);"] {
            assert!(output(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn char_methods() {
        let source = "echo! '7'.isDigit(); echo! '٧'.isDigit(); echo! 'ن'.isLetter(); echo! 'A'.code(); \
            echo! Char.from(66) ?? '?'; echo! Char.from(-1) == null; echo! Char.from(55296) == null;";
        assert_eq!(output(source).unwrap(), "true\nfalse\ntrue\n65\nB\ntrue\ntrue\n");
    }

    #[test]
    fn string_builder_and_a_program_type_of_the_same_name() {
        let source = "import Nawa.Text; var b = new StringBuilder(); b.add(\"a\"); b.add(5); b.addLine(null); \
            b.add([1]); echo! b.length; echo! b.toString(); echo! b.toString().length; b.clear(); echo! b.length; \
            for i in 0..<3000 do b.add(\"x\"); end echo! b.toString().length;";
        assert_eq!(output(source).unwrap(), "10\na5null\n[1]\n10\n0\n3000\n");
        let own = "import Nawa.Text; class StringBuilder public function hi() as Int return 1; end end end \
            echo! new StringBuilder().hi();";
        assert_eq!(output(own).unwrap(), "1\n");
        assert!(output("new StringBuilder();").is_err());
    }

    #[test]
    fn decimals_are_exact() {
        let source = "import Nawa.Decimal; var price as Decimal = 19.99d; var total = price * 3d; echo! total; \
            echo! 0.1d + 0.2d == 0.3d; echo! 1.50d; echo! 10.00d / 4d; echo! -price; echo! 1_000.50d; \
            echo! 2.675d.round(2); echo! 5d.toFixed(2); echo! (-3.2d).abs(); echo! 7.5d % 2d; \
            total += 0.03d; echo! \"total ${total}\"; echo! Int(total); echo! Float(2.5d); echo! String(1.10d); \
            echo! Decimal(4) + (Decimal(\"0.5\") ?? 0d);";
        assert_eq!(output(source).unwrap(), "59.97\ntrue\n1.50\n2.50\n-19.99\n1000.50\n2.68\n5.00\n3.2\n1.5\n\
            total 60.00\n60\n2.5\n1.10\n4.5\n");
        let kinds = "import Nawa.Decimal; var list as Array of Decimal = [2d, 1.5d, -1d]; list.sort(); \
            for x in list do echo! x; end echo! list.contains(1.50d); var m as Decimal? = Decimal(\"x\"); echo! m == null; \
            var a as Any = 3d; if a is Decimal then echo! a + 1d; end echo! 0x1d;";
        assert_eq!(output(kinds).unwrap(), "-1\n1.5\n2\ntrue\ntrue\n4\n29\n");
    }

    #[test]
    fn decimal_errors() {
        for (source, message) in [
            ("class Decimal end echo! 1d;", "has its own"),
            ("import Nawa.Decimal; var n = 1; n += 1d;", "Decimal"),
            ("import Nawa.Decimal; var n = 1d; n += 1.5;", "Decimal"),
            ("import Nawa.Decimal; echo! 1d ** 2;", "Decimal"),
            ("import Nawa.Decimal; var x as Decimal = 5;", "Decimal"),
            ("import Nawa.Decimal; echo! 1d == 1.0;", "Decimal"),
            ("import Nawa.Decimal; echo! Decimal(1.5);", "a Float is not exact"),
            ("import Nawa.Decimal; echo! 1d / 0d;", "division by zero"),
            ("import Nawa.Decimal; var x = 99999999999999999999999999999999999999d; echo! x + x;", "Decimal overflow"),
            ("import Nawa.Decimal; echo! 1d.round(40);", "0 to 28 places"),
        ] {
            let error = output(source).unwrap_err();
            assert!(error.contains(message), "{source}: {error}");
        }
    }

    #[test]
    fn a_program_may_have_its_own_decimal() {
        let source = "import Nawa.Decimal; class Decimal public var v as Int = 7; end end echo! new Decimal().v;";
        assert_eq!(output(source).unwrap(), "7\n");
        let function = "function Decimal(x as Int) as Int return x; end echo! Decimal(2);";
        assert_eq!(output(function).unwrap(), "2\n");
    }

    #[test]
    fn an_int_joins_a_decimal() {
        let source = "import Nawa.Decimal; var q = 3; var p = 2.50d; echo! p * q; echo! q * p; echo! q - p; \
            echo! 10 / 4d; echo! p % 2; var t = 0d; t += q; t *= 2; t -= 1; echo! t; t /= 2; echo! t; \
            echo! p > 2; echo! 3 <= p; echo! 5d == 5; echo! 5 != 5.00d; var m as Decimal? = 4d; echo! m == 4; \
            var n as Int? = null; echo! n == p;";
        assert_eq!(output(source).unwrap(),
            "7.50\n7.50\n0.50\n2.5\n0.50\n5\n2.5\ntrue\nfalse\ntrue\nfalse\ntrue\nfalse\n");
    }

    #[test]
    fn decimal_is_built_in() {
        let source = "var x as Decimal = 1.50d; var a as Array of Decimal = [x, 1d]; a.sort(); \
            echo! a[0] + Decimal(2); echo! x.round(1);";
        assert_eq!(output(source).unwrap(), "3\n1.5\n");
        let own = "function Decimal(n as Int) as Int return n; end echo! Decimal(2); echo! 1.5d + 1;";
        assert_eq!(output(own).unwrap(), "2\n2.5\n");
    }

    #[test]
    fn other_names_of_the_types() {
        let source = "var i as Integer = 5; var d as Double = 2.5; var b as Boolean = true; var c as Character = 'x'; \
            echo! \"${i} ${d} ${b} ${c}\"; echo! Integer(\"7\") ?? 0; echo! Character.from(65) ?? '?'; \
            var a as Any = i; if a is Integer then echo! a + 1; end";
        assert_eq!(output(source).unwrap(), "5 2.5 true x\n7\nA\n6\n");
        let more = "import Nawa.Types.*; var a as Long = 1; var b as Int64 = a; var r as Real = 1.5; \
            var f as Float64 = r; var s as SignedInteger = b; var w as WideString = \"w\"; echo! \"${s} ${f} ${w}\";";
        assert_eq!(output(more).unwrap(), "1 1.5 w\n");
        assert!(output("var a as Short = 1;").unwrap_err().contains("import Nawa.Types.*"));
        let own = "class Byte public var v as Int = 9; end end echo! new Byte().v;";
        assert_eq!(output(own).unwrap(), "9\n");
    }

    #[test]
    fn sized_types_check_what_is_stored() {
        let source = "import Nawa.Types.*; var b as Byte = 200; var sum = b + b; echo! sum; b -= 100; echo! b; \
            var copy = b; echo! copy; var small as Short = -32768; var w as Word = 65535; var bit as Bit = 1; \
            echo! \"${small} ${w} ${bit}\"; echo! Byte(\"12\") ?? 0; echo! Byte(\"300\") == null; \
            var list as Array of Byte = [3, 1, 2]; list.add(0); list.sort(); echo! list[0] + list[3]; echo! list.contains(2); \
            var m as Byte? = null; echo! m == null; m = 7; echo! m ?? 0; \
            var f as Float32 = 0.1; echo! f == 0.1; echo! f > 0.09; var u as UInt = 0;";
        let source = source.replace(" var u as UInt = 0;", "");
        assert_eq!(output(&source).unwrap(),
            "400\n100\n100\n-32768 65535 1\n12\ntrue\n3\ntrue\ntrue\n7\nfalse\ntrue\n");
        for (body, message) in [
            ("var b as Byte = 256;", "does not fit in Byte"),
            ("var b as Byte = 1; var n = 300; b = n;", "does not fit in Byte"),
            ("var b as Byte = 200; b += 100;", "does not fit in Byte"),
            ("var b as Byte = 200; var c = b; c += 100;", "does not fit in Byte"),
            ("var n = -1; var a as Array of Byte = [1]; a[0] = n;", "does not fit in Byte"),
            ("var a as Array of Byte = [1]; var n = 999; a.add(n);", "does not fit in Byte"),
            ("function f(x as Byte) as Int return x; end var n = 256; echo! f(n);", "does not fit in Byte"),
            ("function f(n as Int) as Byte return n; end echo! f(256);", "does not fit in Byte"),
            ("var n = 256; echo! Byte(n);", "does not fit in Byte"),
            ("var b as Byte = 1.5;", "expected Byte"),
            ("var a as Array of Int = [1]; var b as Array of Byte = a;", "expected Array of Byte"),
        ] {
            let error = output(body).unwrap_err();
            assert!(error.contains(message), "{body}: {error}");
        }
        let holders = "class Pixel public var red as Byte = 0; static var count as Byte = 0; \
            function paint(v as Int) as Void self.red = v; end end end \
            record P(age as Byte); var p = new Pixel(); p.paint(255); echo! p.red; echo! new P(40).age; var n = 256; p.paint(n);";
        let error = output(holders).unwrap_err();
        assert!(error.contains("does not fit in Byte"), "{error}");
    }

    #[test]
    fn characters_and_texts_with_limits() {
        let source = "import Nawa.Types.*; var a as AnsiCharacter = 'A'; var w as WideCharacter = 'ن'; \
            var s as ShortString = \"abc\"; var t as AnsiString = \"x\"; s += \"d\"; echo! \"${a}${w} ${s} ${t} ${s.length}\";";
        assert_eq!(output(source).unwrap(), "Aن abcd x 4\n");
        for (body, message) in [
            ("var a as AnsiCharacter = 'ن';", "does not fit in AnsiCharacter"),
            ("var s as ShortString = \"a\".repeat(256);", "at most 255"),
            ("var s as AnsiString = \"\"; s += \"ن\";", "does not fit in AnsiString"),
        ] {
            let error = output(&format!("import Nawa.Types.*; {body}")).unwrap_err();
            assert!(error.contains(message), "{body}: {error}");
        }
    }

    #[test]
    fn unsigned_sixty_four_bits() {
        let source = "import Nawa.Types.*; var big = UnsignedInteger64(\"18446744073709551615\") ?? UnsignedInteger64(0); \
            echo! big; var u as UnsignedInteger = 5; u += 10; u *= 2; echo! u; echo! u / 4; echo! u > 29; echo! u == 30; \
            echo! big >> 60; echo! Int(u) + 1; var list as Array of UnsignedInteger64 = [u, 1]; list.sort(); echo! list[0]; \
            var a as Any = u; echo! a is UnsignedInteger64;";
        assert_eq!(output(source).unwrap(),
            "18446744073709551615\n30\n7\ntrue\ntrue\n15\n31\n1\ntrue\n");
        for (body, message) in [
            ("var u as UnsignedInteger = -1;", "does not fit"),
            ("var u as UnsignedInteger = 1; u -= 2;", "UnsignedInteger64 overflow"),
            ("var u as UnsignedInteger = 1; echo! Int(u - 2);", "UnsignedInteger64 overflow"),
            ("var u as UnsignedInteger = 1; var n as Int = u;", "expected Int"),
        ] {
            let error = output(&format!("import Nawa.Types.*; {body}")).unwrap_err();
            assert!(error.contains(message), "{body}: {error}");
        }
    }

    #[test]
    fn sets_hold_each_value_once() {
        let source = "var s = new Set of Int(); echo! s.add(3); echo! s.add(3); s.add(1); s.add(2); s.remove(1); \
            echo! s.length; echo! s.contains(2); for x in s.items() do echo! x; end \
            var t = new Set of Int(); t.add(2); t.add(9); echo! s.union(t).length; echo! s.intersect(t).length; \
            echo! s.except(t).length; s.clear(); echo! s.length; var names = new Set of String(); names.add(\"a\"); echo! names.length;";
        assert_eq!(output(source).unwrap(),
            "true\nfalse\n2\ntrue\n3\n2\n3\n1\n1\n0\n1\n");
        let own = "class Set public var v as Int = 4; end end echo! new Set().v;";
        assert_eq!(output(own).unwrap(), "4\n");
    }

    #[test]
    fn named_arguments_run_as_written() {
        let source = "function say(n as Int) as Int echo! n; return n; end \
            function three(a as Int, b as Int = say(20), c as Int = 30) as Void echo! \"${a} ${b} ${c}\"; end \
            three(c = say(3), a = say(1)); three(c = say(3), b = say(2), a = say(1)); three(say(1), c = say(3)); \
            class P public var t as String = \"\"; function P(x as String, y as String) as Self self.t = x + y; end end end \
            echo! new P(y = \"b\", x = \"a\").t;";
        assert_eq!(output(source).unwrap(),
            "3\n1\n20\n1 20 3\n3\n2\n1\n1 2 3\n1\n3\n20\n1 20 3\nab\n");
    }
}
