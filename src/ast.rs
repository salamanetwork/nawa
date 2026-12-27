#[derive(Debug, Clone, PartialEq)]
pub enum BinaryOp {
    Or, And,
    Eq, NotEq, Less, LessEq, Greater, GreaterEq,
    Add, Sub, Mul, Div, Rem,
}

#[derive(Debug, Clone, PartialEq)]
pub enum UnaryOp { Not, Neg }

#[derive(Debug, Clone, PartialEq)]
pub struct Arg {
    pub name: Option<String>, // Set for named arguments: step = i
    pub value: Expr,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Int(i64),
    Float(f64),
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
    Array(Vec<Expr>),
    Match {
        subject: Box<Expr>,
        arms: Vec<(Pattern, Expr)>,
        otherwise: Option<Box<Expr>>,
    },
    New { class: String, args: Vec<Arg> },
    Unary(UnaryOp, Box<Expr>),
    Binary(Box<Expr>, BinaryOp, Box<Expr>),
    Coalesce(Box<Expr>, Box<Expr>), // a ?? b
    // "a?.b": the body is a member or call on "It", which stands for a non-null "a"
    Safe(Box<Expr>, Box<Expr>),
    It,
    Field(Box<Expr>, String),
    Call(Box<Expr>, Vec<Arg>),
    Index(Box<Expr>, Box<Expr>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Type {
    pub name: String,
    pub of: Option<Box<Type>>, // Array of String
    pub nullable: bool,        // String?
}

#[derive(Debug, Clone, PartialEq)]
pub enum AssignOp { Set, Add, Sub, Mul, Div, Rem }

#[derive(Debug, Clone, PartialEq)]
pub enum StmtKind {
    Var { name: String, ty: Option<Type>, value: Option<Expr> },
    Const { name: String, ty: Option<Type>, value: Expr },
    If { branches: Vec<(Expr, Vec<Stmt>)>, otherwise: Vec<Stmt> },
    While { condition: Expr, body: Vec<Stmt> },
    For { name: String, from: Expr, to: Expr, inclusive: bool, body: Vec<Stmt> },
    ForEach { name: String, items: Expr, body: Vec<Stmt> }, // for x in array
    Return(Option<Expr>),
    Break,
    Continue,
    MacroCall { name: String, args: Vec<Arg> },
    Assign { target: Expr, op: AssignOp, value: Expr },
    GroupAssign { fields: Vec<String>, values: Vec<Expr> },
    Expr(Expr),
    Block(Vec<Stmt>), // What a macro call expands to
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
}

#[derive(Debug, Default)]
pub struct Program {
    pub functions: Vec<Function>,
    pub classes: Vec<Class>,
    pub interfaces: Vec<Interface>,
    pub enums: Vec<Enum>,
    pub consts: Vec<Field>,
    pub imports: Vec<String>,
    pub macros: Vec<Macro>,
    pub statements: Vec<Stmt>, // Temporary "script mode"
}

#[derive(Debug)]
pub struct Field {
    pub constant: bool,
    pub name: String,
    pub ty: Type,
    pub default: Option<Expr>,
    pub public: bool,
}

#[derive(Debug)]
pub struct Method {
    pub function: Function,
    pub public: bool,
    pub open: bool,
    pub overrides: bool,
}

#[derive(Debug)]
pub struct Class {
    pub open: bool,
    pub parent: Option<String>,
    pub implements: Vec<String>,
    pub invariants: Vec<Contract>,
    pub statics: Vec<Field>,          // Shared by the whole class
    pub static_methods: Vec<Method>, // No "self"
    pub name: String,
    pub fields: Vec<Field>,
    pub methods: Vec<Method>, // The constructor has the class name
    pub line: usize,
}

#[derive(Debug)]
pub struct Interface {
    pub name: String,
    pub methods: Vec<Function>, // Signatures only: no body, no contracts
    pub line: usize,
}

#[derive(Debug)]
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

/// "Math.abs" and the like: a function that lives under a built-in name
pub fn namespace_call(callee: &Expr) -> Option<(&str, &str)> {
    match callee {
        Expr::Field(object, name) => match &**object {
            Expr::Name(space) if space == "Math" || space == "File" => Some((space, name)),
            Expr::Name(space) if space == "Console" && name != "writeLine" => Some((space, name)),
            _ => None,
        },
        _ => None,
    }
}

/// The built-in "Console.writeLine"
pub fn is_console(callee: &Expr) -> bool {
    matches!(callee, Expr::Field(object, name)
        if name == "writeLine" && matches!(&**object, Expr::Name(n) if n == "Console"))
}

/// The built-in "Math.approxEqual"
pub fn is_approx_equal(callee: &Expr) -> bool {
    matches!(callee, Expr::Field(object, name)
        if name == "approxEqual" && matches!(&**object, Expr::Name(n) if n == "Math"))
}

#[derive(Debug, Clone, PartialEq)]
pub enum Pattern {
    Value(Expr),
    Range(Expr, Expr), // 50..99, both ends included
}
