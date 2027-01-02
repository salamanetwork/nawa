// ast.rs: the shape of a program after parsing.
//
// AST means "Abstract Syntax Tree". The parser turns the flat list of tokens
// into a tree that shows what belongs to what. For  a + b * 2  :
//
//         Binary(+)
//         /       \
//     Name(a)   Binary(*)
//               /      \
//           Name(b)   Int(2)
//
// Brackets, ";" and "end" are gone: the shape of the tree already says it.
// Every later step (checker, compiler) works on these types only.
//
// Two main groups:
//   Expr  an expression: something that has a value (1 + 2, f(x), "text")
//   Stmt  a statement: something that is done (var x = 1;  if ... end)
// "Box<Expr>" is a pointer to an Expr. Rust needs it when a type contains
// itself, or its size would never end.

// Operators with two sides (a + b).
#[derive(Debug, Clone, PartialEq)]
pub enum BinaryOp {
    Or, And,
    Eq, NotEq, Less, LessEq, Greater, GreaterEq,
    Add, Sub, Mul, Div, Rem,
    BitOr, BitXor, BitAnd, Shl, Shr, Pow,
}

// Operators with one side:  not x,  -x,  ~x.
#[derive(Debug, Clone, PartialEq)]
pub enum UnaryOp { Not, Neg, BitNot, Plus }

// One argument of a call.
#[derive(Debug, Clone, PartialEq)]
pub struct Arg {
    pub name: Option<String>, // Set for named arguments: step = i
    pub value: Expr,
}

// Every kind of expression. One variant for each.
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Int(i64),
    Float(f64),
    Decimal(String),
    Str(String),
    // A string with ${...} in it: a list of pieces to join, some plain text and
    // some code.
    Interpolation(Vec<Expr>), // "a ${b} c"
    Char(char),
    Bool(bool),
    Null,
    Name(String),
    // "self" and "super".
    SelfRef,
    Super,
    // "result" and "old(x)" are used inside "ensures" only: what the function
    // returns, and what "x" was before it ran.
    ResultValue,
    Old(Box<Expr>),
    Try(Box<Expr>), // "try f()": the Result of a call that may throw
    // The next ones are collections, choices, objects and operators.
    Generic(String, Vec<Type>), // "f of Int", until "generics" names the copy
    Array(Vec<Expr>),
    Match {
        subject: Box<Expr>,
        arms: Vec<Arm>,
        otherwise: Option<Box<Expr>>,
    },
    New { class: String, args: Vec<Arg>, of: Vec<Type> },
    Unary(UnaryOp, Box<Expr>),
    Binary(Box<Expr>, BinaryOp, Box<Expr>),
    Coalesce(Box<Expr>, Box<Expr>), // a ?? b
    // "a?.name" does "a.name" only when "a" is not null. It is kept as two parts:
    // the value "a", and a body that uses "It" in the place of "a".
    // "a?.b": the body is a member or call on "It", which stands for a non-null "a"
    Safe(Box<Expr>, Box<Expr>),
    It,
    Tuple(Vec<Expr>),
    Lambda(Box<Lambda>), // function(x as Int) => x * 2
    Spawn(Box<Expr>),    // "spawn f(x)": holds "function() => f(x)"
    Map(Vec<(Expr, Expr)>), // ["a": 1], or [:] when empty
    Is(Box<Expr>, Type), // value is Int
    // object.name  (first the object, then the member's name).
    Field(Box<Expr>, String),
    Call(Box<Expr>, Vec<Arg>),
    Index(Box<Expr>, Box<Expr>),
    Slice(Box<Expr>, Box<Expr>, Box<Expr>, bool), // a[from..to]; true: with "to"
    // "[from..to step s]": a new array; true: with "to"
    Range(Box<Expr>, Box<Expr>, Option<Box<Expr>>, bool),
}

// A function without a name, used as a value.
// A function written where a value is expected
#[derive(Debug, Clone, PartialEq)]
pub struct Lambda {
    pub params: Vec<Param>,
    pub returns: Option<Type>, // May be left out before "=>"
    pub arrow: Option<Expr>,   // "=> expression"
    pub body: Vec<Stmt>,       // Or statements and "end"
    pub line: usize,
    pub name: Option<String>,  // Of a local function that calls itself
}

// A type as it is written in the code, before anything checks that it exists.
#[derive(Debug, Clone, PartialEq)]
pub struct Type {
    pub name: String,
    pub of: Option<Box<Type>>, // Array of String
    pub nullable: bool,        // String?
    pub items: Vec<Type>,      // Tuple of (String, Int)
}

// "=" and the short forms "+=", "-=", ...   Set is the plain "=".
#[derive(Debug, Clone, PartialEq)]
pub enum AssignOp { Set, Add, Sub, Mul, Div, Rem, BitOr, BitXor, BitAnd, Shl, Shr, Pow }

// Every kind of statement.
#[derive(Debug, Clone, PartialEq)]
pub enum StmtKind {
    // var x as Int = 1;    The type or the value may be left out, not both.
    Var { name: String, ty: Option<Type>, value: Option<Expr> },
    Const { name: String, ty: Option<Type>, value: Expr },
    // if a ... else if b ... else ... end
    // "branches" holds each (condition, statements); "otherwise" is the "else".
    If { branches: Vec<(Expr, Vec<Stmt>)>, otherwise: Vec<Stmt> },
    While { condition: Expr, body: Vec<Stmt> },
    // for i in from..to step s    "inclusive" is true for ".." (the end counts)
    // and false for "..<".
    For { name: String, from: Expr, to: Expr, step: Option<Expr>, inclusive: bool, body: Vec<Stmt> },
    Throw(Expr),
    Assert(Expr),
    Try { body: Vec<Stmt>, catches: Vec<Catch> },
    Unpack { names: Vec<String>, value: Expr }, // var (a, b) = tuple;
    ForEach { name: String, items: Expr, body: Vec<Stmt> }, // for x in array
    Return(Option<Expr>),
    Break,
    Continue,
    MacroCall { name: String, args: Vec<Arg> },
    // x = v;   self.n += 1;   list[0] = v;
    Assign { target: Expr, op: AssignOp, value: Expr },
    GroupAssign { fields: Vec<String>, values: Vec<Expr> },
    // An expression used as a statement, mostly a call:  print(x);
    Expr(Expr),
    Match { subject: Expr, arms: Vec<(Arm, Vec<Stmt>)>, otherwise: Option<Vec<Stmt>> },
    Block(Vec<Stmt>), // What a macro call expands to
    Defer(Box<Stmt>), // Runs when the block it is in is left
}

#[derive(Debug, Clone, PartialEq)]
pub struct Catch {
    pub name: String,
    pub ty: Type,
    pub body: Vec<Stmt>,
    pub line: usize,
}

// A statement with its line, so errors can say where they are.
#[derive(Debug, Clone, PartialEq)]
pub struct Stmt {
    pub line: usize,
    pub kind: StmtKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub name: String,
    pub ty: Type,
    pub default: Option<Expr>,
    pub rest: bool, // "params": takes all the arguments that are left
}

// "requires" (checked when the function starts), "ensures" (when it returns)
// and "invariant" (of a class).
#[derive(Debug, Clone, PartialEq)]
pub struct Contract {
    pub requires: bool, // false => ensures
    pub condition: Expr,
    pub line: usize,
}

// A function or a method.
#[derive(Debug, Clone, PartialEq)]
pub struct Function {
    pub name: String,
    pub params: Vec<Param>,
    pub returns: Type,
    pub contracts: Vec<Contract>,
    pub body: Vec<Stmt>,
    pub line: usize,
    pub native: bool, // Written in Rust; only in the standard library
    pub generics: Vec<String>, // "function f of T(...)"
    pub throws: bool,          // Callers have to deal with its errors
    pub errors: Vec<String>,   // Which errors; none named means any "Error"
    pub bounds: Vec<(String, String)>, // "of T as Comparable"
}

// The whole program: all the files and the library parts it uses, together.
#[derive(Debug, Default, Clone)]
pub struct Program {
    pub templates: Vec<Function>, // Copied for the types of each call
    pub task: Option<Box<Class>>, // "Task of T", copied for what "spawn" gives
    pub notes: std::collections::HashMap<String, String>, // Of those copies
    pub functions: Vec<Function>,
    pub classes: Vec<Class>,
    pub interfaces: Vec<Interface>,
    pub enums: Vec<Enum>,
    pub consts: Vec<Field>,
    pub imports: Vec<String>,
    pub extensions: Vec<Extension>,
    pub macros: Vec<Macro>,
    pub statements: Vec<Stmt>, // Temporary "script mode"
    pub tests: Vec<Function>,  // test "name" ... end
    pub aliases: Vec<(String, Type, usize)>, // type Name = Type; and its line
}

// A field of a class, a static, or a "const".
#[derive(Debug, Clone)]
pub struct Field {
    pub constant: bool,
    pub name: String,
    pub ty: Type,
    pub default: Option<Expr>,
    pub public: bool,
}

#[derive(Debug, Clone)]
pub struct Method {
    pub function: Function,
    pub public: bool,
    pub open: bool,
    pub overrides: bool,
    pub abstract_: bool, // No body: every child class that can be made has one
}

// A class. Records and structs are classes too, with a flag.
#[derive(Debug, Clone)]
pub struct Class {
    pub generics: Vec<String>, // "class Box of T"
    pub record: bool, // Fields set once; compared and printed by value
    pub struct_: bool, // A record whose fields a variable of it may set
    pub protected: Vec<String>, // Members that the children see too
    pub open: bool,
    pub abstract_: bool, // Only its children are made
    pub parent: Option<String>,
    pub cases: Vec<String>, // Of an "enum" with data: the classes "Enum.Case"
    pub implements: Vec<String>,
    pub invariants: Vec<Contract>,
    pub statics: Vec<Field>,          // Shared by the whole class
    pub static_methods: Vec<Method>, // No "self"
    pub name: String,
    pub fields: Vec<Field>,
    pub methods: Vec<Method>, // The constructor has the class name
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct Interface {
    pub name: String,
    pub parents: Vec<String>, // "interface B inherits A"
    pub methods: Vec<Function>,
    pub bodies: Vec<bool>, // Which methods have one of their own
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct Enum {
    pub name: String,
    pub base: Type,
    pub members: Vec<(String, Expr)>,
    pub line: usize,
}

// "macro name!(a, b) ... end": its body is copied to where it is called.
#[derive(Debug, Clone)]
pub struct Macro {
    pub name: String, // With the "!"
    pub params: Vec<String>,
    pub body: Vec<Stmt>,
    pub line: usize,
}

// What a "case" of "match" asks about the value.
#[derive(Debug, Clone, PartialEq)]
pub enum Pattern {
    Value(Expr),
    Range(Expr, Expr), // 50..99, both ends included
    Test(Expr),        // "> 10", "{x: 0}", "[1, ..]": a question about "#subject"
}

/// "case 1, 2 when ready => value;"
#[derive(Debug, Clone, PartialEq)]
pub struct Arm {
    pub patterns: Vec<Pattern>,
    pub guard: Option<Expr>,
    pub value: Expr,
}

/// "extend String ... end": methods added to a built-in type
#[derive(Debug, Clone)]
pub struct Extension {
    pub target: Type, // String, or Array of something
    pub methods: Vec<ExtensionMethod>,
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct ExtensionMethod {
    pub function: Function,
    pub mutating: bool, // Changes the array it is called on
}
