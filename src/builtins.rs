// Functions and methods that come with the language.
// The checker knows their types; here is the list and what they do.
use crate::bytecode::Value;
use crate::heap::{Heap, ARRAY};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Builtin {
    Contains, // String
    Split,
    Trim,
    ToUpper,
    ToLower,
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
            _ => return None,
        })
    }

    /// May make a new array, so the collector has to run first
    pub fn allocates(self) -> bool {
        self == Builtin::Split
    }

    /// Takes the receiver and the arguments from the stack, leaves the result
    pub fn call(self, stack: &mut Vec<Value>, heap: &mut Heap) -> Result<(), String> {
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
        };
        stack.push(result);
        Ok(())
    }
}

fn pop(stack: &mut Vec<Value>) -> Result<Value, String> {
    stack.pop().ok_or_else(|| "internal error: empty stack".to_string())
}

fn pop_text(stack: &mut Vec<Value>) -> Result<std::rc::Rc<str>, String> {
    match pop(stack)? {
        Value::Str(text) => Ok(text),
        _ => Err("internal error: not a String".into()),
    }
}
