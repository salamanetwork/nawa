// NIR, the typed form between the checker and the backends (docs/en/NIR.md).
// A function is a list of blocks; a block is instructions and one terminator.
// Nothing is implicit: every conversion and check is an instruction.
#![allow(dead_code)] // Parts are used from step 2.3 on

pub mod bytegen;
pub mod lower;
pub mod print;
pub mod verify;
#[cfg(test)]
mod tests;

use crate::limits::Limit;

// Types at this level say how a value is stored
#[derive(Debug, Clone, PartialEq)]
pub enum Type {
    Void,
    I64,
    U64,
    F64,
    F32,
    Bool,
    Char,
    Dec,
    Str,
    Obj(usize), // Index into "Module::classes": a class or record
    Iface(String), // Some object that implements the interface
    Array(Box<Type>),
    Map(Box<Type>, Box<Type>),
    Tuple(Vec<Type>),
    List,
    Fn(Vec<Type>, Box<Type>),
    Opt(Box<Type>),
    Any,
}

// A value made once by one instruction (or a parameter)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Reg(pub usize);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockId(pub usize);

// A value written in the program
#[derive(Debug, Clone, PartialEq)]
pub enum Const {
    Int(i64),
    UInt(u64),
    Float(f64),
    Bool(bool),
    Char(char),
    Str(String),
    Dec(String),
    Null(Type), // The "T" of the "opt T" it makes
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BinOp { Add, Sub, Mul, Div, Rem, Pow, BitAnd, BitOr, BitXor, Shl, Shr }

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CmpOp { Eq, Ne, Lt, Le, Gt, Ge }

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UnOp { Neg, Not, BitNot }

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Check { Require, Ensure, Invariant, Assert, Step }

// The four kinds of call
#[derive(Debug, Clone, PartialEq)]
pub enum Callee {
    Function(usize),
    Virtual(usize, usize), // Class and method slot; the first argument is "self"
    Interface(String),     // Method name; the first argument is "self"
    Value(Reg),            // A function value
}

// Instructions work on registers. Each register is written once, which is what
// LLVM expects too; variables are "locals" with Load and Store
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    Const(Const),
    Load(usize),       // A local
    Store(usize, Reg),
    Clear(usize), // The local has no value yet
    LoadStatic(usize),
    StoreStatic(usize, Reg),
    Binary(BinOp, Reg, Reg),
    Compare(CmpOp, Reg, Reg),
    Unary(UnOp, Reg),
    Fit(Limit, Reg),   // Fails unless the value is in the range
    Convert(Reg),      // To the type of the result
    ToString(Reg),
    Concat(Vec<Reg>),
    Wrap(Reg),         // Into "opt T" or "any"
    Unwrap(Reg),       // Out of them, after a check has shown what is inside
    IsNull(Reg),
    Is(Reg, Type),
    New(usize),
    GetField(Reg, usize),
    SetField(Reg, usize, Reg),
    NewArray(Vec<Reg>),
    NewList(Vec<Reg>),
    NewMap(Vec<(Reg, Reg)>),
    NewTuple(Vec<Reg>),
    TupleGet(Reg, usize),
    Index(Reg, Reg),
    SetIndex(Reg, Reg, Reg),
    Slice(Reg, Reg, Reg, bool), // Value, from, to, whether "to" is included
    Len(Reg),
    Closure(usize, Vec<Reg>),   // Function and what it captures
    Call(Callee, Vec<Reg>),     // An error it throws leaves this function
    Native(String, Vec<Reg>),   // A method of the runtime library
    Check(Check, Reg),
    CheckEqual(Reg, Reg),       // "assert a == b": a failure shows both
    Caught,
    HoldTrace,    // Keeps where the error on its way was thrown
    RestoreTrace, // and takes it back
    Args, // What "main" is given                     // The error, first in a catching block
    CheckInvariant,             // Of "self", unless the caller is the object itself
}

#[derive(Debug, Clone, PartialEq)]
pub struct Inst {
    pub result: Option<Reg>,
    pub op: Op,
    pub line: usize,
}

// How a block ends: where control goes next
#[derive(Debug, Clone, PartialEq)]
pub enum Terminator {
    Jump(BlockId),
    Branch(Reg, BlockId, BlockId),
    Return(Option<Reg>),
    Throw(Reg, Option<BlockId>),   // With the block that catches it here
    Rethrow(Reg, Option<BlockId>), // No "catch" took it
    MissingReturn, // The end of a function that has to give a value
    // A call inside "try": the result exists only on the way to "ok"
    Invoke { result: Option<Reg>, callee: Callee, args: Vec<Reg>, ok: BlockId, error: BlockId },
}

#[derive(Debug, Clone, Default)]
pub struct Block {
    pub code: Vec<Inst>,
    pub end: Option<Terminator>, // None only while being built
    pub line: usize,             // Of the terminator
}

// One function: its registers, locals and blocks
#[derive(Debug, Clone)]
pub struct Function {
    pub name: String,
    pub params: Vec<Reg>,
    pub returns: Type,
    pub regs: Vec<Type>,               // The type of each register
    pub locals: Vec<(String, Type)>,
    pub blocks: Vec<Block>,            // The first one is where it starts
    pub external: bool,                // Only the signature: not lowered yet
    pub library: bool,                 // From the standard library
    pub marks: Vec<BlockId>,           // Script: where each top-level part starts
}

#[derive(Debug, Clone)]
pub struct Class {
    pub name: String,
    pub fields: Vec<(String, Type)>,
    pub methods: Vec<usize>, // By slot: the function
    pub parent: Option<usize>,
    pub record: bool,        // Compared and printed by value
    pub invariants: bool,    // Its own or a parent's
    pub interfaces: Vec<String>, // Including the parent's
}

// The whole program
#[derive(Debug, Clone, Default)]
pub struct Module {
    pub classes: Vec<Class>,
    pub statics: Vec<(String, Type)>,
    pub functions: Vec<Function>,
}

impl Function {
    /// A function that is not lowered: only its place in the list counts
    pub fn stub(name: &str) -> Function {
        let mut f = Function::new(name, &[], Type::Void);
        f.external = true;
        f
    }

    pub fn new(name: &str, params: &[Type], returns: Type) -> Function {
        Function {
            name: name.into(),
            params: (0..params.len()).map(Reg).collect(),
            returns,
            regs: params.to_vec(),
            locals: Vec::new(),
            blocks: vec![Block::default()],
            external: false,
            library: false,
            marks: Vec::new(),
        }
    }

    pub fn local(&mut self, name: &str, ty: Type) -> usize {
        self.locals.push((name.into(), ty));
        self.locals.len() - 1
    }

    pub fn block(&mut self) -> BlockId {
        self.blocks.push(Block::default());
        BlockId(self.blocks.len() - 1)
    }

    pub fn register(&mut self, ty: Type) -> Reg {
        self.regs.push(ty);
        Reg(self.regs.len() - 1)
    }

    /// Adds an instruction that gives a value
    pub fn value(&mut self, at: BlockId, ty: Type, op: Op, line: usize) -> Reg {
        let result = self.register(ty);
        self.blocks[at.0].code.push(Inst { result: Some(result), op, line });
        result
    }

    /// Adds an instruction that only does something
    pub fn effect(&mut self, at: BlockId, op: Op, line: usize) {
        self.blocks[at.0].code.push(Inst { result: None, op, line });
    }

    pub fn end(&mut self, at: BlockId, terminator: Terminator) {
        self.blocks[at.0].end = Some(terminator);
    }
}

/// Is "to" the type "from" with "any" in place of some of its parts? Shared
/// generic code sees values that way; the VM holds them the same way
pub fn erases(from: &Type, to: &Type) -> bool {
    let all = |a: &[Type], b: &[Type]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| erases(a, b));
    match (from, to) {
        _ if from == to => true,
        (_, Type::Any) => *from != Type::Void,
        (Type::Opt(a), Type::Opt(b)) | (Type::Array(a), Type::Array(b)) => erases(a, b),
        (Type::Map(k, v), Type::Map(k2, v2)) => erases(k, k2) && erases(v, v2),
        (Type::Tuple(a), Type::Tuple(b)) => all(a, b),
        (Type::Fn(a, r), Type::Fn(b, r2)) => all(a, b) && erases(r, r2),
        _ => false,
    }
}
