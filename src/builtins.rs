// Functions and methods that come with the language.
// The checker knows their types; here is the list and what they do.
use crate::bytecode::Value;
use crate::heap::{Heap, ARRAY};
use crate::text_ops::{self, position, room};
use std::io::{BufRead, Write};

// Adding a method: a name here, in find(), and its code in call()
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Builtin {
    Contains, // String
    Split,
    Trim,
    ToUpper,
    ToLower,
    IndexOf,
    StartsWith,
    EndsWith,
    Replace,
    Repeat,
    PadLeft,
    PadRight,
    Join,
    IsDigit, // Char
    IsLetter,
    IsAlphanumeric,
    IsWhitespace,
    Code,
    CharFrom,
    ToFixed, // Float
    Round,   // Decimal
    DecimalFixed,
    DecimalAbs,
    Add, // Array
    Has, // "contains"
    RemoveAt,
    Sort,
    Abs, // Math
    Min,
    Max,
    Sqrt,
    ReadLine, // Console
    WriteLine,
    ApproxEqual, // Math
    Read, // File
    Write,
    Append,
    ReadBytes,
    WriteBytes,
    Exists,
    Delete,
    Run, // Process
    MapHas,
    MapRemove,
    MapKeys,
    MapValues,
    Copy, // Used by "for x in array", not by programs
    Collect, // Memory; the VM does the work, since it has the roots
    MemoryUsed,
    MemoryLimit,
    ConsoleError,
    DirList,
    DirCreate,
    DirDelete,
    DirExists,
    EnvGet,
    EnvExit,
    TimeNow,
    TimeSleep,
    // Green threads: the VM and the runtime run these themselves
    TaskStart,
    TaskNumber,
    TaskPark,
    TaskWake,
    TaskPause,
    RequireInside, // Array of Int: an index of a rectangular array
    // The memory of "OwnedBuffer of T" (owned.rs). No program can name these
    OwnedMake,
    OwnedFree,
    OwnedLoadInt,
    OwnedLoadLong,
    OwnedLoadFloat,
    OwnedLoadBool,
    OwnedLoadChar,
    OwnedStoreInt,
    OwnedStoreLong,
    OwnedStoreFloat,
    OwnedStoreBool,
    OwnedStoreChar,
    MemoryOwned,
}

// The buffers of this program. A handle is a number that is checked here, so a
// wrong module cannot reach memory that is not a buffer: it holds the place in
// the table and how often that place has been used
#[derive(Default)]
struct OwnedTable {
    slots: Vec<(u32, Option<crate::owned::Block>)>,
    free: Vec<usize>,
    made: u64,      // Buffers made so far
    born: Vec<u64>, // For each place, which of them it holds
}

thread_local! {
    static OWNED: std::cell::RefCell<OwnedTable> = Default::default();
}

impl OwnedTable {
    fn add(&mut self, block: crate::owned::Block) -> i64 {
        let at = self.free.pop().unwrap_or_else(|| {
            self.slots.push((0, None));
            self.slots.len() - 1
        });
        self.slots[at].1 = Some(block);
        self.born.resize(self.slots.len(), 0);
        self.born[at] = self.made;
        self.made += 1;
        (i64::from(self.slots[at].0) << 32) | (at as i64 + 1)
    }

    fn place(&self, handle: i64) -> Result<usize, String> {
        let at = (handle & 0xFFFF_FFFF) as usize;
        match at.checked_sub(1).and_then(|at| self.slots.get(at).map(|slot| (at, slot))) {
            Some((at, (round, Some(_)))) if i64::from(*round) == handle >> 32 => Ok(at),
            _ => Err(crate::owned::GONE.into()),
        }
    }

    // The buffer at a place is destroyed; its old handle stops working
    fn remove(&mut self, at: usize) {
        self.slots[at].1 = None;
        self.slots[at].0 = self.slots[at].0.wrapping_add(1) & 0x7FFF_FFFF;
        self.free.push(at);
    }

    // Destroys the buffers made since "mark" that are still here
    fn release_since(&mut self, mark: u64) {
        for at in 0..self.slots.len() {
            if self.slots[at].1.is_some() && self.born[at] >= mark {
                self.remove(at);
            }
        }
    }

    fn block(&mut self, handle: i64) -> Result<&mut crate::owned::Block, String> {
        let at = self.place(handle)?;
        self.slots[at].1.as_mut().ok_or_else(|| crate::owned::GONE.into())
    }
}

// A run that fails stops at once, and its "defer" never run. That ends a
// program, but a REPL and "nawa test" go on: what the failed run still holds
// is destroyed here. Nothing made before it is touched
pub fn owned_mark() -> u64 {
    OWNED.with(|table| table.borrow().made)
}

pub fn owned_release_since(mark: u64) {
    OWNED.with(|table| table.borrow_mut().release_since(mark));
}

fn owned_call(builtin: Builtin, stack: &mut Vec<Value>) -> Result<Value, String> {
    use Builtin::*;
    let wrong = || String::from("internal error: not for a buffer");
    OWNED.with(|table| {
        let table = &mut *table.borrow_mut();
        Ok(match builtin {
            OwnedMake => {
                let format = pop_int(stack)?;
                let block = crate::owned::Block::new(pop_int(stack)?, format)?;
                Value::Int(table.add(block))
            }
            // Nothing to give back after a move: the handle is then 0
            OwnedFree => {
                let handle = pop_int(stack)?;
                if handle != 0 {
                    let at = table.place(handle)?;
                    table.remove(at);
                }
                Value::Nothing
            }
            OwnedLoadInt | OwnedLoadLong | OwnedLoadFloat | OwnedLoadBool | OwnedLoadChar => {
                let index = pop_int(stack)?;
                let block = table.block(pop_int(stack)?)?;
                match builtin {
                    OwnedLoadInt => Value::Int(block.load(index)? as i64),
                    OwnedLoadLong => Value::ULong(block.load(index)?),
                    OwnedLoadFloat => Value::Float(block.load_float(index)?),
                    OwnedLoadBool => Value::Bool(block.load(index)? != 0),
                    _ => Value::Char(char::from_u32(block.load(index)? as u32).ok_or_else(wrong)?),
                }
            }
            _ => {
                let value = stack.pop().ok_or_else(wrong)?;
                let index = pop_int(stack)?;
                let block = table.block(pop_int(stack)?)?;
                match value {
                    Value::Int(v) => block.store(index, v as u64)?,
                    Value::ULong(v) => block.store(index, v)?,
                    Value::Float(v) => block.store_float(index, v)?,
                    Value::Bool(v) => block.store(index, u64::from(v))?,
                    Value::Char(v) => block.store(index, u64::from(v as u32))?,
                    _ => return Err(wrong()),
                }
                Value::Nothing
            }
        })
    })
}

impl Builtin {
    /// `owner` is the kind of value the method is called on
    pub fn find(owner: &str, name: &str) -> Option<Builtin> {
        use Builtin::*;
        Some(match (owner, name) {
            ("String", "contains") => Contains,
            ("String", "split") => Split,
            ("String", "trim") => Trim,
            ("String", "toUpper") => ToUpper,
            ("String", "toLower") => ToLower,
            ("String", "indexOf") => IndexOf,
            ("String", "startsWith") => StartsWith,
            ("String", "endsWith") => EndsWith,
            ("String", "replace") => Replace,
            ("String", "repeat") => Repeat,
            ("String", "padLeft") => PadLeft,
            ("String", "padRight") => PadRight,
            ("Array", "joinText") => Join,
            ("Char", "isDigit") => IsDigit,
            ("Char", "isLetter") => IsLetter,
            ("Char", "isAlphanumeric") => IsAlphanumeric,
            ("Char", "isWhitespace") => IsWhitespace,
            ("Char", "code") => Code,
            ("Float", "toFixed") => ToFixed,
            ("Decimal", "round") => Round,
            ("Decimal", "toFixed") => DecimalFixed,
            ("Decimal", "abs") => DecimalAbs,
            ("Array" | "List", "add") => Add,
            ("Array" | "List", "contains") => Has,
            ("Array" | "List", "removeAt") => RemoveAt,
            ("Array", "sort") => Sort,
            ("Array", "requireInside") => RequireInside,
            ("owned memory", "make") => OwnedMake,
            ("owned memory", "free") => OwnedFree,
            ("owned memory", "loadInt") => OwnedLoadInt,
            ("owned memory", "loadLong") => OwnedLoadLong,
            ("owned memory", "loadFloat") => OwnedLoadFloat,
            ("owned memory", "loadBool") => OwnedLoadBool,
            ("owned memory", "loadChar") => OwnedLoadChar,
            ("owned memory", "storeInt") => OwnedStoreInt,
            ("owned memory", "storeLong") => OwnedStoreLong,
            ("owned memory", "storeFloat") => OwnedStoreFloat,
            ("owned memory", "storeBool") => OwnedStoreBool,
            ("owned memory", "storeChar") => OwnedStoreChar,
            ("Memory", "owned") => MemoryOwned,
            ("Map", "has") => MapHas,
            ("Map", "remove") => MapRemove,
            ("Map", "keys") => MapKeys,
            ("Map", "values") => MapValues,
            ("Math", "abs") => Abs,
            ("Math", "min") => Min,
            ("Math", "max") => Max,
            ("Math", "sqrt") => Sqrt,
            ("Console", "readLine") => ReadLine,
            ("Memory", "collect") => Collect,
            ("Memory", "used") => MemoryUsed,
            ("Memory", "limit") => MemoryLimit,
            ("Console", "error") => ConsoleError,
            ("Directory", "list") => DirList,
            ("Directory", "create") => DirCreate,
            ("Directory", "delete") => DirDelete,
            ("Directory", "exists") => DirExists,
            ("Env", "get") => EnvGet,
            ("Env", "exit") => EnvExit,
            ("Time", "now") => TimeNow,
            ("Time", "sleep") => TimeSleep,
            ("Scheduler", "start") => TaskStart,
            ("Scheduler", "newNumber") => TaskNumber,
            ("Scheduler", "park") => TaskPark,
            ("Scheduler", "wake") => TaskWake,
            ("Scheduler", "pause") => TaskPause,
            ("File", "read") => Read,
            ("File", "write") => Write,
            ("File", "append") => Append,
            ("File", "readBytes") => ReadBytes,
            ("File", "writeBytes") => WriteBytes,
            ("File", "exists") => Exists,
            ("File", "delete") => Delete,
            ("Process", "start") => Run,
            ("Console", "writeLine") => WriteLine,
            ("Math", "approxEqual") => ApproxEqual,
            _ => return None,
        })
    }

    /// May make a new array, so the collector has to run first
    pub fn allocates(self) -> bool {
        matches!(self, Builtin::Split | Builtin::Copy | Builtin::MapKeys | Builtin::MapValues
            | Builtin::ReadBytes | Builtin::Run
            | Builtin::DirList)
    }

    // The arguments are on the stack in order, so they are popped from the last to the first
    /// Takes the receiver and the arguments from the stack, leaves the result
    pub fn call(
        self,
        stack: &mut Vec<Value>,
        heap: &mut Heap,
        input: &mut dyn BufRead,
        out: &mut dyn Write,
    ) -> Result<(), String> {
        use Builtin::*;
        let result = match self {
            Collect => Value::Nothing,
            MemoryOwned => Value::Int(crate::owned::live()),
            OwnedMake | OwnedFree | OwnedLoadInt | OwnedLoadLong | OwnedLoadFloat | OwnedLoadBool
            | OwnedLoadChar | OwnedStoreInt | OwnedStoreLong | OwnedStoreFloat | OwnedStoreBool
            | OwnedStoreChar => owned_call(self, stack)?,
            MemoryUsed => Value::Int(i64::try_from(crate::meter::used()).unwrap_or(i64::MAX)),
            ConsoleError => {
                let text = pop_text(stack)?;
                out.flush().map_err(|e| e.to_string())?;
                eprintln!("{text}");
                Value::Nothing
            }
            DirList => match crate::system::list(&*pop_text(stack)?) {
                Some(names) => {
                    let handle = heap.allocate(ARRAY, 0);
                    *heap.fields(handle)? =
                        names.into_iter().map(|n| Value::Str(n.into())).collect();
                    Value::Object(handle)
                }
                None => Value::Null,
            },
            DirCreate => Value::Bool(std::fs::create_dir_all(&*pop_text(stack)?).is_ok()),
            DirDelete => Value::Bool(std::fs::remove_dir(&*pop_text(stack)?).is_ok()),
            DirExists => Value::Bool(std::path::Path::new(&*pop_text(stack)?).is_dir()),
            EnvGet => std::env::var(&*pop_text(stack)?)
                .map_or(Value::Null, |v| Value::Str(v.into())),
            EnvExit => {
                let Some(Value::Int(code)) = stack.pop() else {
                    return Err("internal error: not a code".into());
                };
                out.flush().map_err(|e| e.to_string())?;
                std::process::exit(i32::try_from(code).map_err(|_| "not an exit code")?);
            }
            TimeNow => Value::Int(crate::system::now()),
            TaskStart | TaskNumber | TaskPark | TaskWake | TaskPause => {
                return Err("internal error: not run here".into());
            }
            TimeSleep => {
                let Some(Value::Int(time)) = stack.pop() else {
                    return Err("internal error: not a time".into());
                };
                out.flush().map_err(|e| e.to_string())?;
                crate::system::sleep(time)?;
                Value::Nothing
            }
            MemoryLimit => {
                let Some(Value::Int(bytes)) = stack.pop() else {
                    return Err("internal error: not a number of bytes".into());
                };
                let bytes = u64::try_from(bytes).map_err(|_| "a memory limit cannot be negative")?;
                crate::meter::set_limit(bytes);
                Value::Nothing
            }
            Contains => {
                let part = pop_text(stack)?;
                Value::Bool(pop_text(stack)?.contains(&*part))
            }
            Split => {
                let separator = pop_text(stack)?;
                if separator.is_empty() {
                    return Err("'split' needs a separator".into());
                }
                let text = pop_text(stack)?;
                let handle = heap.allocate(ARRAY, 0);
                *heap.fields(handle)? =
                    text.split(&*separator).map(|part| Value::Str(part.into())).collect();
                Value::Object(handle)
            }
            Trim => Value::Str(pop_text(stack)?.trim().into()),
            ToUpper => Value::Str(pop_text(stack)?.to_uppercase().into()),
            ToLower => Value::Str(pop_text(stack)?.to_lowercase().into()),
            IndexOf => {
                let part = pop_text(stack)?;
                let text = pop_text(stack)?;
                // Counted in characters, like "length"
                text_ops::index_of(&text, &part).map_or(Value::Null, Value::Int)
            }
            StartsWith | EndsWith => {
                let part = pop_text(stack)?;
                let text = pop_text(stack)?;
                Value::Bool(if self == StartsWith {
                    text.starts_with(&*part)
                } else {
                    text.ends_with(&*part)
                })
            }
            Replace => {
                let new = pop_text(stack)?;
                let old = pop_text(stack)?;
                Value::Str(text_ops::replace(&pop_text(stack)?, &old, &new)?.into())
            }
            Repeat => {
                let count = pop_int(stack)?;
                Value::Str(text_ops::repeat(&pop_text(stack)?, count)?.into())
            }
            PadLeft | PadRight => {
                let fill = match pop(stack)? {
                    Value::Char(c) => c,
                    _ => return Err("internal error: not a Char".into()),
                };
                let width = pop_int(stack)?;
                let text = pop_text(stack)?;
                Value::Str(text_ops::pad(&text, width, fill, self == PadLeft)?.into())
            }
            Join => {
                let separator = pop_text(stack)?;
                let mut text = String::new();
                for (i, part) in heap.fields(pop_array(stack)?)?.iter().enumerate() {
                    if i > 0 {
                        text.push_str(&separator);
                    }
                    text.push_str(&part.to_string());
                    room(text.len())?;
                }
                Value::Str(text.into())
            }
            IsDigit | IsLetter | IsAlphanumeric | IsWhitespace | Code => {
                let Value::Char(c) = pop(stack)? else {
                    return Err("internal error: not a Char".into());
                };
                match self {
                    IsDigit => Value::Bool(c.is_ascii_digit()),
                    IsLetter => Value::Bool(c.is_alphabetic()),
                    IsAlphanumeric => Value::Bool(c.is_alphanumeric()),
                    IsWhitespace => Value::Bool(c.is_whitespace()),
                    _ => Value::Int(i64::from(u32::from(c))),
                }
            }
            CharFrom => match pop(stack)? {
                Value::Int(code) => u32::try_from(code).ok()
                    .and_then(char::from_u32)
                    .map_or(Value::Null, Value::Char),
                _ => return Err("internal error: not an Int".into()),
            },
            ToFixed => {
                let digits = pop_int(stack)?;
                let Value::Float(value) = pop(stack)? else {
                    return Err("internal error: not a Float".into());
                };
                Value::Str(text_ops::to_fixed(value, digits)?.into())
            }
            Round | DecimalFixed => {
                let places = match pop(stack)? {
                    Value::Int(p @ 0..=28) => p as u32,
                    Value::Int(p) => return Err(format!("a Decimal has 0 to 28 places, not {p}")),
                    _ => return Err("internal error: not an Int".into()),
                };
                let Value::Decimal(value) = pop(stack)? else {
                    return Err("internal error: not a Decimal".into());
                };
                let rounded = value.round(places)?;
                if self == Round {
                    Value::Decimal(rounded.into())
                } else {
                    Value::Str(rounded.to_string().into())
                }
            }
            DecimalAbs => match pop(stack)? {
                Value::Decimal(value) => Value::Decimal(value.abs()?.into()),
                _ => return Err("internal error: not a Decimal".into()),
            },
            Add => {
                let value = pop(stack)?;
                heap.fields(pop_array(stack)?)?.push(value);
                Value::Nothing // "add" is Void
            }
            Has => {
                let wanted = pop(stack)?;
                let items = heap.fields(pop_array(stack)?)?.clone();
                Value::Bool(items.iter().any(|item| heap.equals(item, &wanted)))
            }
            RemoveAt => {
                let index = match pop(stack)? {
                    Value::Int(index) => index,
                    _ => return Err("internal error: not an Int".into()),
                };
                let items = heap.fields(pop_array(stack)?)?;
                let at = position(index, items.len())?;
                items.remove(at)
            }
            RequireInside => {
                let axis = pop_int(stack)?;
                let index = pop_int(stack)?;
                let shape = heap.fields(pop_array(stack)?)?.clone();
                // A negative axis asks only that the size of a dimension is one
                if axis == -2 {
                    // "reshape": "index" items were asked for, the shape holds others
                    let held: i64 = shape.iter().map(|v| if let Value::Int(n) = v { *n } else { 0 }).product();
                    return Err(format!("reshape: the new sizes hold {index} items, the array holds {held}"));
                }
                if axis < 0 {
                    if index < 0 {
                        return Err(format!("a dimension cannot be {index}"));
                    }
                } else {
                    let size = match shape.get(axis as usize) {
                        Some(Value::Int(size)) => *size,
                        _ => return Err("internal error: not a shape".into()),
                    };
                    if index < 0 || index >= size {
                        return Err(format!("index {index} is outside dimension {axis} of size {size}"));
                    }
                }
                Value::Nothing
            }
            Sort => {
                heap.fields(pop_array(stack)?)?.sort_by(order);
                Value::Nothing // "sort" is Void
            }
            Abs => match pop(stack)? {
                Value::Int(v) => Value::Int(v.checked_abs().ok_or("integer overflow")?),
                Value::Float(v) => Value::Float(v.abs()),
                _ => return Err("internal error: not a number".into()),
            },
            Min | Max => {
                let (b, a) = (pop(stack)?, pop(stack)?);
                match (a, b) {
                    (Value::Int(a), Value::Int(b)) => {
                        Value::Int(if self == Min { a.min(b) } else { a.max(b) })
                    }
                    (Value::Float(a), Value::Float(b)) => {
                        Value::Float(if self == Min { a.min(b) } else { a.max(b) })
                    }
                    _ => return Err("internal error: not two numbers".into()),
                }
            }
            Sqrt => match pop(stack)? {
                Value::Float(v) => Value::Float(text_ops::sqrt(v)?),
                _ => return Err("internal error: not a Float".into()),
            },
            ReadLine => {
                let mut line = String::new();
                let read = input.read_line(&mut line)
                    .map_err(|e| format!("cannot read the input: {e}"))?;
                if read == 0 {
                    Value::Null // The input has ended
                } else {
                    let line = line.strip_suffix('\n').unwrap_or(&line);
                    Value::Str(line.strip_suffix('\r').unwrap_or(line).into())
                }
            }
            // A problem with the file is a value the program can check
            Read => {
                let path = pop_text(stack)?;
                crate::system::read_text(&path).map_or(Value::Null, |text| Value::Str(text.into()))
            }
            Write => {
                let text = pop_text(stack)?;
                let path = pop_text(stack)?;
                Value::Bool(std::fs::write(&*path, text.as_bytes()).is_ok())
            }
            Append => {
                let text = pop_text(stack)?;
                let path = pop_text(stack)?;
                let added = std::fs::OpenOptions::new().append(true).create(true).open(&*path)
                    .and_then(|mut file| file.write_all(text.as_bytes()));
                Value::Bool(added.is_ok())
            }
            ReadBytes => {
                let path = pop_text(stack)?;
                match crate::system::read_file(&path) {
                    Some(bytes) => {
                        let handle = heap.allocate(ARRAY, 0);
                        *heap.fields(handle)? =
                            bytes.into_iter().map(|b| Value::Int(i64::from(b))).collect();
                        Value::Object(handle)
                    }
                    None => Value::Null,
                }
            }
            WriteBytes => {
                let items = heap.fields(pop_array(stack)?)?;
                let bytes: Option<Vec<u8>> = items.iter()
                    .map(|v| match v {
                        Value::Int(n) => u8::try_from(*n).ok(),
                        _ => None,
                    })
                    .collect();
                let path = pop_text(stack)?;
                Value::Bool(bytes.map_or(false, |b| std::fs::write(&*path, b).is_ok()))
            }
            Exists => Value::Bool(std::path::Path::new(&*pop_text(stack)?).exists()),
            Delete => Value::Bool(std::fs::remove_file(&*pop_text(stack)?).is_ok()),
            Run => {
                let Some(Value::Int(timeout)) = stack.pop() else {
                    return Err("internal error: not a time".into());
                };
                let items = heap.fields(pop_array(stack)?)?;
                let args: Vec<String> = items.iter().map(|v| v.to_string()).collect();
                let program = pop_text(stack)?;
                out.flush().map_err(|e| e.to_string())?;
                match crate::system::run(&program, &args, timeout) {
                    Some((code, output, errors)) => {
                        let parts = [code.to_string(), output, errors];
                        let handle = heap.allocate(ARRAY, 0);
                        *heap.fields(handle)? =
                            parts.into_iter().map(|p| Value::Str(p.into())).collect();
                        Value::Object(handle)
                    }
                    None => Value::Null,
                }
            }
            WriteLine => {
                let value = heap.show(&pop(stack)?);
                writeln!(out, "{value}").map_err(|e| e.to_string())?;
                Value::Nothing
            }
            ApproxEqual => match (pop(stack)?, pop(stack)?) {
                (Value::Float(b), Value::Float(a)) => Value::Bool(text_ops::approx_equal(a, b)),
                _ => return Err("internal error: not two Floats".into()),
            },
            MapHas => {
                let key = pop(stack)?;
                Value::Bool(heap.map_get(pop_array(stack)?, &key)?.is_some())
            }
            MapRemove => {
                let key = pop(stack)?;
                Value::Bool(heap.map_remove(pop_array(stack)?, &key)?)
            }
            MapKeys | MapValues => {
                let first = usize::from(self == MapValues);
                let items: Vec<Value> = heap.fields(pop_array(stack)?)?
                    .iter().skip(first).step_by(2).cloned().collect();
                let handle = heap.allocate(ARRAY, 0);
                *heap.fields(handle)? = items;
                Value::Object(handle)
            }
            Copy => {
                let items = match pop(stack)? {
                    Value::Str(text) => text.chars().map(Value::Char).collect(),
                    Value::Object(handle) => heap.fields(handle)?.clone(),
                    _ => return Err("internal error: nothing to loop over".into()),
                };
                let handle = heap.allocate(ARRAY, 0);
                *heap.fields(handle)? = items;
                Value::Object(handle)
            }
        };
        stack.push(result);
        Ok(())
    }
}

fn pop(stack: &mut Vec<Value>) -> Result<Value, String> {
    stack.pop().ok_or_else(|| "internal error: empty stack".to_string())
}

fn pop_array(stack: &mut Vec<Value>) -> Result<usize, String> {
    match pop(stack)? {
        Value::Object(handle) => Ok(handle),
        _ => Err("internal error: not an array".into()),
    }
}

fn pop_int(stack: &mut Vec<Value>) -> Result<i64, String> {
    match pop(stack)? {
        Value::Int(n) => Ok(n),
        _ => Err("internal error: not an Int".into()),
    }
}

// The checker lets "sort" see one of these types at a time
fn order(a: &Value, b: &Value) -> std::cmp::Ordering {
    match (a, b) {
        (Value::Int(a), Value::Int(b)) => a.cmp(b),
        (Value::Float(a), Value::Float(b)) => a.total_cmp(b),
        (Value::Char(a), Value::Char(b)) => a.cmp(b),
        (Value::ULong(a), Value::ULong(b)) => a.cmp(b),
        (Value::Decimal(a), Value::Decimal(b)) => a.cmp(b),
        (Value::Str(a), Value::Str(b)) => a.cmp(b),
        _ => std::cmp::Ordering::Equal,
    }
}

fn pop_text(stack: &mut Vec<Value>) -> Result<crate::text::Text, String> {
    match pop(stack)? {
        Value::Str(text) => Ok(text),
        _ => Err("internal error: not a String".into()),
    }
}

#[cfg(test)]
mod owned_tests {
    use super::OwnedTable;
    use crate::owned::Block;

    // A module could be written to ask for any handle: none but a live one
    #[test]
    fn a_failed_run_gives_back_only_its_own_buffers() {
        let mut table = OwnedTable::default();
        let old = table.add(Block::new(1, 8).unwrap());
        for _ in 0..100 {
            let mark = table.made;
            let new = table.add(Block::new(4, 8).unwrap());
            table.release_since(mark);
            assert!(table.block(new).is_err());
        }
        assert!(table.block(old).is_ok());
        assert!(table.slots.len() == 2, "a freed place is used again");
    }

    #[test]
    fn a_handle_that_is_not_a_live_buffer_is_refused() {
        let mut table = OwnedTable::default();
        for handle in [0, 1, -1, 99, i64::MAX] {
            assert!(table.block(handle).is_err(), "{handle}");
        }
        let first = table.add(Block::new(2, 4).unwrap());
        assert!(table.block(first).is_ok());
        let at = table.place(first).unwrap();
        table.slots[at] = (table.slots[at].0 + 1, None);
        table.free.push(at);
        assert!(table.block(first).is_err());
        // The place is used again, and the old handle still is not good
        let second = table.add(Block::new(1, 8).unwrap());
        assert!(table.block(second).is_ok());
        assert!(table.block(first).is_err());
    }
}
