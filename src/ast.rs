#[derive(Debug, Clone, PartialEq)]
pub enum BinaryOp {
    Or, And,
    Eq, NotEq, Less, LessEq, Greater, GreaterEq,
    Add, Sub, Mul, Div, Rem,
    BitOr, BitXor, BitAnd, Shl, Shr, Pow,
}

#[derive(Debug, Clone, PartialEq)]
pub enum UnaryOp { Not, Neg, BitNot }

#[derive(Debug, Clone, PartialEq)]
pub struct Arg {
    pub name: Option<String>, // Set for named arguments: step = i
    pub value: Expr,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Int(i64),
    Float(f64),
    Decimal(String),
    Str(String),
    Interpolation(Vec<Expr>), // "a ${b} c"
    Char(char),
    Bool(bool),
    Null,
    Name(String),
    SelfRef,
    Super,
    ResultValue,
    Old(Box<Expr>),
    Try(Box<Expr>), // "try f()": the Result of a call that may throw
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
    // "a?.b": the body is a member or call on "It", which stands for a non-null "a"
    Safe(Box<Expr>, Box<Expr>),
    It,
    Tuple(Vec<Expr>),
    Lambda(Box<Lambda>), // function(x as Int) => x * 2
    Spawn(Box<Expr>),    // "spawn f(x)": holds "function() => f(x)"
    Map(Vec<(Expr, Expr)>), // ["a": 1], or [:] when empty
    Is(Box<Expr>, Type), // value is Int
    Field(Box<Expr>, String),
    Call(Box<Expr>, Vec<Arg>),
    Index(Box<Expr>, Box<Expr>),
    Slice(Box<Expr>, Box<Expr>, Box<Expr>, bool), // a[from..to]; true: with "to"
    // "[from..to step s]": a new array; true: with "to"
    Range(Box<Expr>, Box<Expr>, Option<Box<Expr>>, bool),
}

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

#[derive(Debug, Clone, PartialEq)]
pub struct Type {
    pub name: String,
    pub of: Option<Box<Type>>, // Array of String
    pub nullable: bool,        // String?
    pub items: Vec<Type>,      // Tuple of (String, Int)
}

#[derive(Debug, Clone, PartialEq)]
pub enum AssignOp { Set, Add, Sub, Mul, Div, Rem, BitOr, BitXor, BitAnd, Shl, Shr, Pow }

#[derive(Debug, Clone, PartialEq)]
pub enum StmtKind {
    Var { name: String, ty: Option<Type>, value: Option<Expr> },
    Const { name: String, ty: Option<Type>, value: Expr },
    If { branches: Vec<(Expr, Vec<Stmt>)>, otherwise: Vec<Stmt> },
    While { condition: Expr, body: Vec<Stmt> },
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
    Assign { target: Expr, op: AssignOp, value: Expr },
    GroupAssign { fields: Vec<String>, values: Vec<Expr> },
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

#[derive(Debug, Clone, PartialEq)]
pub struct Contract {
    pub requires: bool, // false => ensures
    pub condition: Expr,
    pub line: usize,
}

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

#[derive(Debug, Clone)]
pub struct Macro {
    pub name: String, // With the "!"
    pub params: Vec<String>,
    pub body: Vec<Stmt>,
    pub line: usize,
}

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
