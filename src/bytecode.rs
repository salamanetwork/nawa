use crate::text::Text;
use crate::decimal::Decimal;
use crate::limits::Limit;
use crate::builtins::Builtin;
use std::{collections::HashMap, fmt, rc::Rc};

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Nothing, // A declared variable with no value yet
    Null,    // The "null" written in the program
    Int(i64),
    Float(f64),
    Bool(bool),
    Char(char),
    Str(Text),
    Decimal(Rc<Decimal>),
    ULong(u64),
    Object(usize), // Handle into the heap
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Nothing => write!(f, "<no value>"),
            Value::Null => write!(f, "null"),
            Value::Int(v) => write!(f, "{v}"),
            Value::Float(v) => write!(f, "{v:?}"), // Keeps "2.0"
            Value::Bool(v) => write!(f, "{v}"),
            Value::Char(v) => write!(f, "{v}"),
            Value::Str(v) => write!(f, "{v}"),
            Value::Decimal(v) => write!(f, "{v}"),
            Value::ULong(v) => write!(f, "{v}"),
            Value::Object(_) => write!(f, "<object>"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Op {
    Constant(usize),
    Load(usize),
    Store(usize),
    Pop,
    Raise(usize), // Moves the value this far below the top to the top
    Add, Sub, Mul, Div, Rem, Neg, Not,
    BitOr, BitXor, BitAnd, Shl, Shr, Pow, BitNot,
    Eq, NotEq, Less, LessEq, Greater, GreaterEq,
    Jump(usize),
    JumpIfFalse(usize),
    JumpIfNotNull(usize), // Keeps the value and jumps, or drops the null
    JumpIfNull(usize),    // Jumps over a "?." and keeps the null as its result
    CheckBool,
    CheckInt,
    Concat(usize),
    Call(usize),
    New(usize), // Class index
    Invoke(usize, usize), // Method slot and argument count (with self)
    GetField(usize),
    SetField(usize), // Pops the value, then the object
    Dup,
    ToInt,       // Int(x): text that is not a number gives null
    ToFloat,
    ToDecimal,   // Decimal(x): text that is not a number gives null
    Fit(Limit),  // A value going into a sized type
    ToString,
    Is(TypeTest), // Pops a value, pushes whether it has that type
    Builtin(Builtin), // A method or function from builtins.rs
    LoadStatic(usize),
    StoreStatic(usize),
    Dup2,            // Copies the top two values
    NewArray(usize), // Takes this many values from the stack
    NewList(usize),
    Try(usize),  // Where to go if an error is thrown
    EndTry,
    Throw,
    Rethrow, // No "catch" matched; the error keeps its line
    Assert,   // Pops a Bool
    AssertEq, // "assert a == b": pops both, so a failure can show them
    MakeClosure(usize, usize), // Function index and number of captures
    CallValue(usize),          // Calls the function below this many values
    NewMap(usize), // Takes this many key and value pairs
    Args,            // The command-line arguments as an array
    GetIndex,
    Slice(bool), // Takes a value and two ends; true: the last one is included
    SetIndex,
    Length,
    InvokeNamed(usize, usize), // Interface call: name index, argument count
    CheckInvariant,            // Runs the invariants of "self"
    Invariant,                 // Pops the result of one "invariant"
    Return,
    Require,       // Pops the result of a "requires"
    Ensure,        // Pops the result of an "ensures"
    MissingReturn, // Reached the end of a non-Void function
}

#[derive(Debug, Default, Clone)]
pub struct Chunk {
    pub code: Vec<Op>,
    pub lines: Vec<usize>, // lines[i] is the source line of code[i]
    pub constants: Vec<Value>,
}

#[derive(Debug, Default)]
pub struct FunctionCode {
    pub name: String,
    pub arity: usize,
    pub is_method: bool, // Slot 0 holds "self"
    pub chunk: Chunk,
}

#[derive(Debug)]
pub struct Bytecode {
    pub functions: Vec<FunctionCode>,
    pub field_counts: Vec<usize>, // One entry per class
    pub vtables: Vec<Vec<usize>>,  // Per class: slot -> function index
    pub named: Vec<HashMap<usize, usize>>, // Per class: name index -> function
    pub invariants: Vec<Option<usize>>,    // Per class: the checking function
    pub entry: usize,
    pub tests: Vec<(String, usize)>, // Name and where running it starts
    // What a REPL session needs to go on where it stopped
    pub statements: Vec<usize>, // Where each top-level statement starts, and the end
    pub statics: Vec<(String, usize, usize)>, // By place: name and the code that sets it
    pub callables: Vec<(usize, String)>, // Functions that can be values, by a fixed name
    pub shapes: Vec<crate::heap::Shape>, // One per class
    pub class_sets: Vec<Vec<bool>>, // Which classes count as one type
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TypeTest {
    Int,
    Float,
    Bool,
    Char,
    Str,
    List,
    Decimal,
    ULong,
    Classes(usize), // Index into "class_sets"
}
