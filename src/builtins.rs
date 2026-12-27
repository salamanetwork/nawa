// Functions and methods that come with the language.
// The checker knows their types; here is the list and what they do.
use crate::bytecode::Value;
use crate::heap::{Heap, ARRAY};
use std::io::{BufRead, Write};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Builtin {
    Contains, // String
    Split,
    Trim,
    ToUpper,
    ToLower,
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
    MapHas,
    MapRemove,
    MapKeys,
    MapValues,
    Copy, // Used by "for x in array", not by programs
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
            ("Array" | "List", "add") => Add,
            ("Array" | "List", "contains") => Has,
            ("Array" | "List", "removeAt") => RemoveAt,
            ("Array", "sort") => Sort,
            ("Map", "has") => MapHas,
            ("Map", "remove") => MapRemove,
            ("Map", "keys") => MapKeys,
            ("Map", "values") => MapValues,
            ("Math", "abs") => Abs,
            ("Math", "min") => Min,
            ("Math", "max") => Max,
            ("Math", "sqrt") => Sqrt,
            ("Console", "readLine") => ReadLine,
            ("File", "read") => Read,
            ("File", "write") => Write,
            ("Console", "writeLine") => WriteLine,
            ("Math", "approxEqual") => ApproxEqual,
            _ => return None,
        })
    }

    /// May make a new array, so the collector has to run first
    pub fn allocates(self) -> bool {
        matches!(self, Builtin::Split | Builtin::Copy | Builtin::MapKeys | Builtin::MapValues)
    }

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
                Value::Float(v) if v >= 0.0 => Value::Float(v.sqrt()),
                Value::Float(v) => return Err(format!("'sqrt' of a negative number: {v:?}")),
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
                std::fs::read_to_string(&*path)
                    .map_or(Value::Null, |text| Value::Str(text.into()))
            }
            Write => {
                let text = pop_text(stack)?;
                let path = pop_text(stack)?;
                Value::Bool(std::fs::write(&*path, text.as_bytes()).is_ok())
            }
            WriteLine => {
                let value = heap.show(&pop(stack)?);
                writeln!(out, "{value}").map_err(|e| e.to_string())?;
                Value::Nothing
            }
            ApproxEqual => match (pop(stack)?, pop(stack)?) {
                (Value::Float(b), Value::Float(a)) => Value::Bool(approx_equal(a, b)),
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

pub fn position(index: i64, length: usize) -> Result<usize, String> {
    usize::try_from(index).ok()
        .filter(|i| *i < length)
        .ok_or_else(|| format!("index {index} is out of range (length {length})"))
}

// Close enough, relative to the size of the numbers
fn approx_equal(a: f64, b: f64) -> bool {
    const ABSOLUTE: f64 = 1e-12; // For values near zero
    const RELATIVE: f64 = 1e-9;
    if a == b {
        return true; // Also covers equal infinities
    }
    let difference = (a - b).abs();
    difference.is_finite() && difference <= ABSOLUTE.max(RELATIVE * a.abs().max(b.abs()))
}

// The checker lets "sort" see one of these types at a time
fn order(a: &Value, b: &Value) -> std::cmp::Ordering {
    match (a, b) {
        (Value::Int(a), Value::Int(b)) => a.cmp(b),
        (Value::Float(a), Value::Float(b)) => a.total_cmp(b),
        (Value::Char(a), Value::Char(b)) => a.cmp(b),
        (Value::Str(a), Value::Str(b)) => a.cmp(b),
        _ => std::cmp::Ordering::Equal,
    }
}

fn pop_text(stack: &mut Vec<Value>) -> Result<std::rc::Rc<str>, String> {
    match pop(stack)? {
        Value::Str(text) => Ok(text),
        _ => Err("internal error: not a String".into()),
    }
}
