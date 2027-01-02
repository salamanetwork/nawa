// checker.rs: finds type mistakes before anything runs.
//
// For every expression it works out a type (the enum Ty) and compares it with
// what the place needs. It does not change the tree. What the compiler must know
// and could not work out again is noted by node address: the class of each
// "object.member" (Owners), values to check on entry to a sized type (Narrows),
// and copies of templates to make (Request).
//
// Order of work (check_all / check_with): collect every declaration, check each
// declaration's own rules, then check the bodies.
//
// "Narrowing": after "if x != null" the variable x is known not to be null until
// it is assigned. learned_when says what a condition proves.

// Static type checker: runs on the AST before any bytecode is generated.
use crate::bytecode::Value;
use crate::limits::Limit;
use crate::ast::*;
use crate::builtins::Builtin;
use crate::classes::{self, Classes, Info};
use crate::loader::{LIBRARY, STRIDE};
use std::{cell::RefCell, collections::HashMap, fmt};

// The checker's own idea of a type. "Type" (ast.rs) is what was written; Ty is
// what it means, with every name looked up
#[derive(Debug, Clone, PartialEq)]
enum Ty {
    Int,
    Float,
    Decimal,
    ULong,        // UnsignedInteger64
    Sized(Limit), // A built-in type with a narrower range
    Bool,
    Char,
    Str,
    Void,
    Array(Box<Ty>),
    Object(String),
    Enum(String),
    Optional(Box<Ty>), // "T?": a T or null
    Null,              // The type of "null" itself
    Printable,         // Library only: any value that can be written out
    Number,            // Library only: Int or Float
    Param(String),     // "T": a type that is not known here
    Map(Box<Ty>, Box<Ty>),
    Function(Vec<Ty>, Box<Ty>),
    Any,               // Some value; "is" tells which type it has
    List,              // Holds "Any?" values
    Tuple(Vec<Ty>),    // Fixed size, each place has its own type
}

// How a type is shown in error messages: the way a program writes it
impl fmt::Display for Ty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Ty::Str => write!(f, "String"),
            Ty::ULong => write!(f, "UnsignedInteger64"),
            Ty::Sized(limit) => write!(f, "{}", limit.name()),
            Ty::Object(name) | Ty::Enum(name) => write!(f, "{name}"),
            Ty::Array(inner) => write!(f, "Array of {inner}"),
            Ty::Optional(inner) => match &**inner {
                Ty::Array(element) => write!(f, "Array? of {element}"),
                other => write!(f, "{other}?"),
            },
            Ty::Null => write!(f, "null"),
            Ty::Param(name) => write!(f, "{name}"),
            Ty::Map(key, value) => write!(f, "Map of ({key}, {value})"),
            Ty::Function(params, returns) => {
                let params: Vec<String> = params.iter().map(Ty::to_string).collect();
                write!(f, "function({}) as {returns}", params.join(", "))
            }
            Ty::Tuple(items) => {
                let items: Vec<String> = items.iter().map(Ty::to_string).collect();
                write!(f, "Tuple of ({})", items.join(", "))
            }
            other => write!(f, "{other:?}"),
        }
    }
}

/// Puts call arguments in parameter order. The compiler uses it too.
pub fn order_args<'e>(f: &Function, args: &'e [Arg]) -> Result<Vec<Option<&'e Expr>>, String> {
    let mut ordered = vec![None; f.params.len()];
    for (position, arg) in args.iter().enumerate() {
        let target = match &arg.name {
            Some(n) => f.params.iter().position(|p| p.name == *n)
                .ok_or_else(|| format!("'{}' has no parameter '{n}'", f.name))?,
            None => position,
        };
        let place = ordered.get_mut(target)
            .ok_or_else(|| format!("too many arguments for '{}'", f.name))?;
        if place.replace(&arg.value).is_some() {
            return Err(format!("parameter given twice in call to '{}'", f.name));
        }
    }
    Ok(ordered)
}

const NULL_HINT: &str = "it may be null: check '!= null' first \
                         (copy a field into a variable to check it)";

// "truth" says whether the condition came out true or false. "not" flips it;
// "and" being true (or "or" being false) tells something about both sides
// What is known about variables when "condition" turns out to be "truth":
// not null (no type), or of the type named by "is"
fn learned_when<'e>(condition: &'e Expr, truth: bool, found: &mut Vec<(&'e str, Option<&'e Type>)>) {
    match condition {
        Expr::Unary(UnaryOp::Not, inner) => learned_when(inner, !truth, found),
        Expr::Is(value, ty) if truth => {
            if let Expr::Name(name) = &**value {
                found.push((name, Some(ty)));
            }
        }
        Expr::Binary(left, op @ (BinaryOp::NotEq | BinaryOp::Eq), right)
            if (*op == BinaryOp::NotEq) == truth =>
        {
            if let (Expr::Name(name), Expr::Null) | (Expr::Null, Expr::Name(name)) =
                (&**left, &**right)
            {
                found.push((name, None));
            }
        }
        // "a and b" is true, or "a or b" is false: both sides are known
        Expr::Binary(left, op @ (BinaryOp::And | BinaryOp::Or), right)
            if (*op == BinaryOp::And) == truth =>
        {
            learned_when(left, truth, found);
            learned_when(right, truth, found);
        }
        _ => {}
    }
}

// A loop or a branch that assigns a variable cancels what was known about it
// Every variable that is given a new value somewhere inside these statements
fn assigned<'e>(body: &'e [Stmt], found: &mut Vec<&'e str>) {
    for s in body {
        match &s.kind {
            StmtKind::Assign { target: Expr::Name(name), .. } => found.push(name),
            StmtKind::If { branches, otherwise } => {
                for (_, b) in branches {
                    assigned(b, found);
                }
                assigned(otherwise, found);
            }
            StmtKind::While { body, .. }
            | StmtKind::For { body, .. }
            | StmtKind::ForEach { body, .. }
            | StmtKind::Block(body) => {
                assigned(body, found);
            }
            StmtKind::Defer(deferred) => assigned(std::slice::from_ref(&**deferred), found),
            StmtKind::Match { arms, otherwise, .. } => {
                arms.iter().for_each(|(_, b)| assigned(b, found));
                otherwise.iter().for_each(|b| assigned(b, found));
            }
            StmtKind::Try { body, catches } => {
                assigned(body, found);
                catches.iter().for_each(|c| assigned(&c.body, found));
            }
            _ => {}
        }
    }
}

// Like "always_returns", but "break" and "continue" also leave the block
fn always_leaves(body: &[Stmt]) -> bool {
    body.iter().any(|s| match &s.kind {
        StmtKind::Return(_) | StmtKind::Throw(_) | StmtKind::Break | StmtKind::Continue => true,
        StmtKind::Try { body, catches } => {
            always_leaves(body) && catches.iter().all(|c| always_leaves(&c.body))
        }
        StmtKind::If { branches, otherwise } => {
            branches.iter().all(|(_, b)| always_leaves(b)) && always_leaves(otherwise)
        }
        // The cases cover everything, or there is an "else"
        StmtKind::Match { arms, otherwise, .. } => {
            arms.iter().all(|(_, b)| always_leaves(b))
                && otherwise.as_ref().map_or(true, |b| always_leaves(b))
        }
        _ => false,
    })
}

// Simple rule: a "return", or an if/else where every branch returns
fn always_returns(body: &[Stmt]) -> bool {
    body.iter().any(|s| match &s.kind {
        StmtKind::Return(_) | StmtKind::Throw(_) => true,
        StmtKind::Try { body, catches } => {
            always_returns(body) && catches.iter().all(|c| always_returns(&c.body))
        }
        StmtKind::If { branches, otherwise } => {
            branches.iter().all(|(_, b)| always_returns(b)) && always_returns(otherwise)
        }
        StmtKind::Match { arms, otherwise, .. } => {
            arms.iter().all(|(_, b)| always_returns(b))
                && otherwise.as_ref().map_or(true, |b| always_returns(b))
        }
        _ => false,
    })
}

type Checked = Result<(), String>;

/// For every "object.member" node: the class of the object.
/// The keys are only compared, never dereferenced.
pub type Owners = HashMap<*const Expr, String>;
pub type Narrows = HashMap<*const Expr, Limit>;

// What is known about the whole program. The RefCells let checking, which only
// borrows this, still record what it finds
struct Globals<'a> {
    functions: HashMap<&'a str, &'a Function>,
    classes: Classes<'a>,
    interfaces: HashMap<&'a str, &'a Interface>,
    enums: HashMap<&'a str, &'a Enum>,
    consts: HashMap<&'a str, &'a Field>,
    decimal: bool, // False if the program has its own type "Decimal"
    owners: RefCell<Owners>,
    narrows: RefCell<Narrows>, // Values to check on their way into a sized type
    added: Vec<Added<'a>>,
    templates: HashMap<&'a str, &'a Function>,
    requests: RefCell<Vec<Request>>,        // Copies still to be made
    inferred: RefCell<HashMap<String, Ty>>, // What copies with no "as" return
    inferring: RefCell<Vec<(String, Option<Ty>)>>,
    notes: &'a HashMap<String, String>,
}

/// A call that needs a copy of a template
pub struct Request {
    pub node: *const Expr, // The name called
    pub template: String,
    pub types: Vec<(String, Type)>, // By parameter, or by generic name
    pub line: usize,
}

// The requests are given back even when "result" is an error: copies come first
pub struct CheckResult {
    pub result: Result<(Owners, Narrows), String>,
    pub requests: Vec<Request>,
    pub inferred: HashMap<String, Type>,
}

// What stands for "not known yet" in a function that returns what it returns
const UNKNOWN: &str = "?";

// The reverse direction: a Ty written back as a Type, for inferred signatures
fn written_type(ty: &Ty) -> Type {
    let named = |name: &str| Type { name: name.into(), of: None, nullable: false, items: Vec::new() };
    let with = |name: &str, of: &Ty| Type { of: Some(Box::new(written_type(of))), ..named(name) };
    match ty {
        Ty::Array(of) => with("Array", of),
        Ty::Optional(inner) => Type { nullable: true, ..written_type(inner) },
        Ty::Map(key, value) => {
            Type { items: vec![written_type(key), written_type(value)], ..named("Map") }
        }
        Ty::Tuple(items) => Type { items: items.iter().map(written_type).collect(), ..named("Tuple") },
        Ty::Function(params, returns) => {
            Type { items: params.iter().map(written_type).collect(), ..with("function", returns) }
        }
        other => named(&other.to_string()),
    }
}

// A method added by "extend", with its types worked out
struct Added<'a> {
    target: Ty,
    params: Vec<Ty>,
    returns: Ty,
    method: &'a ExtensionMethod,
}

// What a List holds
fn any_or_null() -> Ty {
    Ty::Optional(Box::new(Ty::Any))
}

// Byte reads back as Int: arithmetic on small types is Int arithmetic
// The type a sized one is a narrower form of: what reading it gives
fn base(limit: Limit) -> Ty {
    match limit {
        Limit::Float32 => Ty::Float,
        Limit::AnsiChar | Limit::WideChar => Ty::Char,
        Limit::ShortString | Limit::AnsiString => Ty::Str,
        Limit::UInt64 => Ty::ULong,
        _ => Ty::Int,
    }
}

// The type of a value once read from a variable of a narrow type
fn decay(ty: Ty) -> Ty {
    match ty {
        Ty::Sized(limit) => base(limit),
        Ty::Optional(inner) => Ty::Optional(Box::new(decay(*inner))),
        other => other,
    }
}

fn decay_elements(ty: &Ty) -> Ty {
    match ty {
        Ty::Array(element) => match &**element {
            Ty::ULong => Ty::Array(Box::new(Ty::Int)),
            other => Ty::Array(Box::new(decay(other.clone()))),
        },
        other => other.clone(),
    }
}

// For generic calls: replace each "T" by the type found for it
// What the generic names stand for in this call
fn substitute(ty: &Ty, types: &HashMap<String, Ty>) -> Ty {
    let inner = |t: &Ty| Box::new(substitute(t, types));
    match ty {
        Ty::Param(name) => types.get(name).cloned().unwrap_or_else(|| ty.clone()),
        Ty::Array(element) => Ty::Array(inner(element)),
        Ty::Map(key, value) => Ty::Map(inner(key), inner(value)),
        Ty::Tuple(items) => Ty::Tuple(items.iter().map(|i| substitute(i, types)).collect()),
        Ty::Function(params, returns) => Ty::Function(
            params.iter().map(|p| substitute(p, types)).collect(),
            inner(returns),
        ),
        Ty::Optional(t) => match substitute(t, types) {
            done @ Ty::Optional(_) => done,
            other => Ty::Optional(Box::new(other)),
        },
        other => other.clone(),
    }
}

// Is there a generic name anywhere in this type?
fn mentions(ty: &Ty) -> bool {
    match ty {
        Ty::Param(_) => true,
        Ty::Array(a) | Ty::Optional(a) => mentions(a),
        Ty::Map(a, b) => mentions(a) || mentions(b),
        Ty::Tuple(items) => items.iter().any(mentions),
        Ty::Function(params, returns) => params.iter().any(mentions) || mentions(returns),
        _ => false,
    }
}

// Walks the parameter type and the argument type side by side; the first type found for "T" stays
// Matches a parameter's type with an argument's, to find the generic names
fn unify(param: &Ty, found: &Ty, types: &mut HashMap<String, Ty>) {
    match (param, found) {
        // A generic name never stands for a type that may be null
        (Ty::Param(name), found) => {
            if !matches!(found, Ty::Optional(_) | Ty::Null | Ty::Void) {
                types.entry(name.clone()).or_insert_with(|| found.clone());
            }
        }
        (Ty::Optional(p), Ty::Optional(f)) => unify(p, f, types),
        (Ty::Optional(p), f) => unify(p, f, types),
        (Ty::Array(p), Ty::Array(f)) => unify(p, f, types),
        (Ty::Map(pk, pv), Ty::Map(fk, fv)) => {
            unify(pk, fk, types);
            unify(pv, fv, types);
        }
        (Ty::Tuple(p), Ty::Tuple(f)) => p.iter().zip(f).for_each(|(p, f)| unify(p, f, types)),
        (Ty::Function(pp, pr), Ty::Function(fp, fr)) => {
            pp.iter().zip(fp).for_each(|(p, f)| unify(p, f, types));
            unify(pr, fr, types);
        }
        _ => {}
    }
}

struct Variable {
    name: String,
    ty: Ty,
    // Changes while the body is walked, without the variable itself changing
    narrowed: RefCell<Option<Ty>>, // What a check has shown it to be here
    constant: bool,
}

// The state while one body is checked: the variables in scope and where we are
struct Checker<'a> {
    globals: &'a Globals<'a>,
    class: Option<&'a Info<'a>>, // Set inside a method
    variables: Vec<Variable>,
    checks: RefCell<Vec<(usize, Option<Ty>)>>, // Narrowed variables and what they were
    receivers: RefCell<Vec<(Ty, Expr)>>, // What "It" stands for inside "?."
    scope_start: usize,
    returns: Option<Ty>, // Set inside a function
    result: Option<Ty>,  // Set inside "ensures"
    in_ensures: bool,
    static_of: Option<&'a str>, // Set inside a static method
    restricted: bool, // In the constructor of an "open" class
    no_body: bool,    // An abstract method: it is never the code that runs
    this: Option<Ty>,  // The type of "self" inside "extend"
    mutating: bool,    // In a "mutating" method of "extend"
    generics: Vec<String>, // Names like "T" that are types here
    constructing: bool, // Where a record's fields get their value
    // A lambda copies the variables it uses, so it may not assign to them
    captured: usize, // Variables below this were copied into a function value
    used: RefCell<Vec<String>>, // Which of them it reads
    in_lambda: bool,
    // Errors that may leave here: what the function declares, plus what the
    // "try" blocks around catch. Each one covers its subclasses.
    allowed: Vec<String>,
    line: usize,
}

// "throws" without names means any Error
// What a function may throw
fn errors_of(f: &Function) -> Vec<String> {
    match (f.throws, f.errors.is_empty()) {
        (false, _) => Vec::new(),
        (true, true) => vec!["Error".into()],
        (true, false) => f.errors.clone(),
    }
}

// Is "error" one of the listed classes, or a subclass of one?
fn covered(classes: &Classes, error: &str, list: &[String]) -> bool {
    let mut name = Some(error);
    while let Some(n) = name {
        if list.iter().any(|allowed| allowed == n) {
            return true;
        }
        name = classes.get(n).and_then(|c| c.def.parent.as_deref());
    }
    false
}

// Everything about the program that is known before any declaration is read
fn empty_globals(program: &Program) -> Globals<'_> {
    Globals {
        templates: program.templates.iter().map(|f| (f.name.as_str(), f)).collect(),
        requests: RefCell::default(),
        inferred: RefCell::default(),
        inferring: RefCell::default(),
        notes: &program.notes,
        functions: HashMap::new(),
        classes: Classes::new(),
        interfaces: HashMap::new(),
        enums: HashMap::new(),
        consts: HashMap::new(),
        // A program's own "Decimal" wins over the built-in one
        decimal: !program.classes.iter().map(|c| &c.name)
                .chain(program.interfaces.iter().map(|i| &i.name))
                .chain(program.enums.iter().map(|e| &e.name))
                .any(|n| n == "Decimal"),
        owners: RefCell::default(),
        narrows: RefCell::default(),
        added: Vec::new(),
    }
}

// The entry point
pub fn check_all(program: &Program) -> CheckResult {
    let mut globals = empty_globals(program);
    let result = check_with(&mut globals, program);
    let inferred = globals.inferred.take().iter()
        .map(|(name, ty)| (name.clone(), written_type(ty)))
        .collect();
    CheckResult { result, requests: globals.requests.take(), inferred }
}

// The names of the program, and the layout of its classes. Nothing inside a
// body is looked at yet
fn declare<'a>(globals: &mut Globals<'a>, program: &'a Program) -> Result<(), String> {
    for f in &program.functions {
        if is_conversion(&f.name) {
            return Err(format!("line {}: '{}' is a built-in name", f.line, f.name));
        }
        if globals.functions.insert(f.name.as_str(), f).is_some() {
            return Err(format!("line {}: '{}' is defined twice", f.line, f.name));
        }
    }
    // Classes, interfaces and enums share one set of names
    let mut taken = std::collections::HashSet::new();
    for class in &program.classes {
        let builtin = ["Int", "Float", "Bool", "Char", "String", "Void", "Array", "Self", "Printable", "Number", "Any", "List", "Tuple", "Map"];
        if builtin.contains(&class.name.as_str())
            || !taken.insert(class.name.as_str())
        {
            return Err(format!("line {}: the name '{}' is taken", class.line, class.name));
        }
        let fields = class.fields.iter().map(|f| &f.name);
        let mut names: Vec<&String> =
            fields.chain(class.methods.iter().map(|m| &m.function.name)).collect();
        names.extend(class.statics.iter().map(|f| &f.name));
        names.extend(class.static_methods.iter().map(|m| &m.function.name));
        // Sorted, so two equal names are next to each other
        names.sort();
        if names.windows(2).any(|w| w[0] == w[1]) {
            return Err(format!("line {}: duplicate member in '{}'", class.line, class.name));
        }
    }

    for i in &program.interfaces {
        if !taken.insert(i.name.as_str()) {
            return Err(format!("line {}: the name '{}' is taken", i.line, i.name));
        }
        globals.interfaces.insert(i.name.as_str(), i);
    }
    for e in &program.enums {
        if !taken.insert(e.name.as_str()) {
            return Err(format!("line {}: the name '{}' is taken", e.line, e.name));
        }
        check_enum(e).map_err(|m| format!("line {}: {m}", e.line))?;
        globals.enums.insert(e.name.as_str(), e);
    }
    // classes.rs works out inheritance, field order and the virtual table
    globals.classes = classes::build(program)?;
    Ok(())
}

/// "nawa checked file.nw": one pass of the checker, and the copies it asks
/// for. For comparing with the checker written in Nawa
pub fn report(program: &Program) -> String {
    let found = check_all(program);
    let mut made = match found.result {
        Ok(_) => String::from("ok"),
        Err(message) => format!("error {message}"),
    };
    for r in found.requests {
        made += &format!("\nrequest {} @{}", r.template, r.line);
        for (name, ty) in &r.types {
            made += &format!(" {name}:{}", crate::dump::kind(ty));
        }
    }
    made
}

/// "nawa declarations file.nw": what "declare" finds, one line for each class.
/// For comparing with the checker written in Nawa
pub fn declarations(program: &Program) -> Result<String, String> {
    let mut globals = empty_globals(program);
    declare(&mut globals, program)?;
    let mut made = String::from("ok");
    for class in &program.classes {
        let info = &globals.classes[class.name.as_str()];
        let fields: Vec<String> = info.fields.iter()
            .map(|(f, owner)| format!("{}@{}", f.name, owner.name))
            .collect();
        let methods: Vec<String> = info.vtable.iter()
            .map(|s| {
                let (name, first) = (&s.method.function.name, s.root.function.line);
                format!("{name}@{}:{first}", s.owner.name)
            })
            .collect();
        made += &format!(
            "\nclass {} fields={} methods={} invariants={} interfaces={}",
            class.name,
            fields.join(","),
            methods.join(","),
            info.invariants.len(),
            info.interfaces.join(","),
        );
    }
    Ok(made)
}

fn check_with<'a>(
    globals: &mut Globals<'a>,
    program: &'a Program,
) -> Result<(Owners, Narrows), String> {
    declare(globals, program)?;
    for field in &program.consts {
        let mut c = Checker::new(&globals, None);
        c.constant(field).map_err(|m| format!("constant '{}': {m}", field.name))?;
        if globals.consts.insert(field.name.as_str(), field).is_some() {
            return Err(format!("constant '{}' is defined twice", field.name));
        }
    }

    // Methods added by "extend" need their types before any body that may call them
    let added = extensions(&globals, program)?;
    globals.added = added;
    for a in &globals.added {
        let f = &a.method.function;
        if f.native {
            continue;
        }
        let mut c = Checker::new(&globals, None);
        c.this = Some(a.target.clone());
        c.mutating = a.method.mutating;
        c.generics = generic_names(&a.target);
        c.generics.extend(f.generics.iter().cloned());
        c.function(f, false).map_err(|m| format!("line {}: {m}", c.line))?;
    }
    // Now the bodies. Every function gets a Checker of its own
    for f in &program.functions {
        let mut c = Checker::new(globals, None);
        c.generics = f.generics.clone();
        c.function(f, false).map_err(|m| {
            let note = program.notes.get(&f.name).map_or("", String::as_str);
            format!("line {}: {m}{note}", c.line)
        })?;
    }
    for class in &program.classes {
        // "function f of U(...)": each call gets its own copy, so it is not virtual
        for m in class.methods.iter().chain(&class.static_methods) {
            let f = &m.function;
            if f.generics.is_empty() {
                continue;
            }
            let why = if m.open || m.overrides || m.abstract_ {
                "cannot be 'open', 'override' or 'abstract'"
            } else if f.name == class.name {
                "is the constructor: only the class itself takes 'of' there"
            } else if f.native {
                "cannot be 'native'"
            } else {
                continue;
            };
            return Err(format!("line {}: the generic method '{}' {why}", f.line, f.name));
        }
        for field in &class.fields {
            // A field default sees neither "self" nor variables
            let mut c = Checker::new(&globals, None);
            c.line = class.line;
            c.field_default(field).map_err(|m| format!("line {}: {m}", c.line))?;
        }
        let info = &globals.classes[class.name.as_str()];
        // A slot is one virtual method: "root" declared it first. A call through the
        // parent only knows the root's "throws", so an override may not add errors
        // Whoever calls through a parent or an interface must know about errors
        for slot in &info.vtable {
            let known = errors_of(&slot.root.function);
            for error in errors_of(&slot.method.function) {
                if !covered(&globals.classes, &error, &known) {
                    return Err(format!(
                        "line {}: '{}' cannot throw {error}: the method it overrides does not",
                        slot.method.function.line, slot.method.function.name
                    ));
                }
            }
        }
        for name in &info.interfaces {
            for wanted in &globals.interfaces[*name].methods {
                let Some((_, slot)) = info.slot(&wanted.name) else { continue };
                let known = errors_of(wanted);
                for error in errors_of(&slot.root.function) {
                    if !covered(&globals.classes, &error, &known) {
                        return Err(format!(
                            "line {}: '{}' cannot throw {error}: '{name}' does not declare it",
                            class.line, wanted.name
                        ));
                    }
                }
            }
        }
        if let (Some(parent), None) = (&class.parent, info.constructor()) {
            let throws = globals.classes[parent.as_str()].constructor()
                .map_or(false, |m| m.function.throws);
            if throws {
                return Err(format!(
                    "line {}: '{}' needs a constructor: the one of '{parent}' can throw",
                    class.line, class.name
                ));
            }
        }
        // Without a constructor, "super()" is added for you
        if let (Some(parent), None) = (&class.parent, info.constructor()) {
            let needs_args = globals.classes[parent.as_str()].constructor().map_or(false, |m| {
                !m.public || m.function.params.iter().any(|p| p.default.is_none())
            });
            if needs_args {
                return Err(format!(
                    "line {}: '{}' needs a constructor that calls super(...)",
                    class.line, class.name
                ));
            }
        }
        for invariant in &class.invariants {
            let mut c = Checker::new(&globals, Some(info));
            c.line = invariant.line;
            c.invariant(&invariant.condition)
                .map_err(|m| format!("line {}: {m}", c.line))?;
        }
        for field in &class.statics {
            let mut c = Checker::new(&globals, None);
            c.line = class.line;
            if !field.default.as_ref().map_or(false, is_constant) {
                return Err(format!(
                    "line {}: static '{}' needs a constant value", class.line, field.name
                ));
            }
            if field.constant {
                c.constant(field).map_err(|m| format!("line {}: {m}", c.line))?;
            } else {
                c.field_default(field).map_err(|m| format!("line {}: {m}", c.line))?;
            }
        }
        for method in &class.static_methods {
            if method.function.native {
                check_native(&class.name, &method.function)
                    .map_err(|m| format!("line {}: {m}", method.function.line))?;
                continue;
            }
            let mut c = Checker::new(&globals, None);
            c.static_of = Some(&class.name);
            c.generics = method.function.generics.clone();
            c.function(&method.function, false)
                .map_err(|m| format!("line {}: {m}", c.line))?;
        }
        for method in &class.methods {
            let mut c = Checker::new(&globals, Some(info));
            let constructor = method.function.name == class.name;
            c.no_body = method.abstract_;
            c.generics = method.function.generics.clone();
            c.function(&method.function, constructor)
                .map_err(|m| format!("line {}: {m}", c.line))?;
        }
    }
    // "throws A, B" names kinds of Error
    let methods = program.classes.iter()
        .flat_map(|c| c.methods.iter().chain(&c.static_methods))
        .map(|m| &m.function)
        .chain(program.extensions.iter().flat_map(|e| &e.methods).map(|m| &m.function));
    let signatures = program.interfaces.iter().flat_map(|i| &i.methods);
    for f in program.functions.iter().chain(methods).chain(signatures) {
        for error in &f.errors {
            if !covered(&globals.classes, error, &["Error".into()]) {
                return Err(format!("line {}: 'throws {error}': '{error}' is not an Error", f.line));
            }
        }
    }
    let mut named = std::collections::HashSet::new();
    for test in &program.tests {
        if !named.insert(&test.name) {
            return Err(format!("line {}: there is already a test \"{}\"", test.line, test.name));
        }
        let mut c = Checker::new(&globals, None);
        c.function(test, false).map_err(|m| format!("line {}: {m}", c.line))?;
    }
    let mut script = Checker::new(&globals, None);
    script.allowed = vec!["Error".into()];
    for s in &program.statements {
        script.statement(s).map_err(|m| format!("line {}: {m}", script.line))?;
    }
    // The only signatures "main" may have
    if let Some(main) = globals.functions.get("main") {
        let args_ok = match main.params.as_slice() {
            [] => true,
            [p] => {
                p.ty.name == "Array"
                    && !p.ty.nullable
                    && p.ty.of.as_ref().map_or(false, |t| t.name == "String" && !t.nullable)
            }
            _ => false,
        };
        if !args_ok || main.returns.name != "Void" || main.returns.nullable {
            return Err(format!(
                "line {}: main must be 'main(args as Array of String) as Void'",
                main.line
            ));
        }
    }
    Ok((globals.owners.take(), globals.narrows.take()))
}

// "native" means: the body is Rust code in builtins.rs
// The library may declare only what builtins.rs really has
fn check_native(class: &str, f: &Function) -> Checked {
    if f.line / STRIDE < LIBRARY {
        return Err("only the standard library can declare 'native'".into());
    }
    Builtin::find(class, &f.name)
        .map(|_| ())
        .ok_or_else(|| format!("there is no native '{class}.{}'", f.name))
}

fn generic_names(target: &Ty) -> Vec<String> {
    match target {
        Ty::Array(element) if matches!(**element, Ty::Param(_)) => vec!["T".into()],
        Ty::Map(..) => vec!["K".into(), "V".into()],
        _ => Vec::new(),
    }
}

// Works out the types of every method that "extend" adds
fn extensions<'a>(globals: &Globals<'a>, program: &'a Program) -> Result<Vec<Added<'a>>, String> {
    let mut added: Vec<Added<'a>> = Vec::new();
    for extension in &program.extensions {
        let fail = |line: usize, m: String| format!("line {line}: {m}");
        let mut c = Checker::new(globals, None);
        c.generics = match extension.target.name.as_str() {
            "Array" => vec!["T".into()],
            "Map" => vec!["K".into(), "V".into()],
            _ => Vec::new(),
        };
        let target = c.resolve(&extension.target).map_err(|m| fail(extension.line, m))?;
        if !matches!(target, Ty::Str | Ty::Char | Ty::Float | Ty::Decimal | Ty::List | Ty::Array(_) | Ty::Map(..)) {
            return Err(fail(extension.line, format!("cannot extend {target}")));
        }
        for method in &extension.methods {
            let f = &method.function;
            if f.name == "length" {
                return Err(fail(f.line, "'length' is already there".into()));
            }
            if method.mutating && matches!(target, Ty::Str | Ty::Char | Ty::Float | Ty::Decimal) {
                return Err(fail(f.line, format!("a {target} never changes")));
            }
            if f.native {
                let kind = match target {
                    Ty::Str => "String",
                    Ty::Char => "Char",
                    Ty::Float => "Float",
                    Ty::Decimal => "Decimal",
                    Ty::List => "List",
                    Ty::Map(..) => "Map",
                    _ => "Array",
                };
                check_native(kind, f).map_err(|m| fail(f.line, m))?;
            }
            // One name may not mean two things for the same value
            // A program's method may have the name of a library one: it wins
            let library = |line: usize| line / STRIDE >= LIBRARY;
            let clash = added.iter().filter(|a| library(a.method.function.line) == library(f.line)).any(|a| {
                let generic = Ty::Array(Box::new(Ty::Param("T".into())));
                a.method.function.name == f.name
                    && (a.target == target
                        || (matches!(target, Ty::Array(_)) && a.target == generic)
                        || (matches!(a.target, Ty::Array(_)) && target == generic))
            });
            if clash {
                return Err(fail(f.line, format!("'{}' is already added to {target}", f.name)));
            }
            // "function map of U": names of its own, beside those of the value
            if let Some(taken) = f.generics.iter().find(|g| c.generics.contains(g)) {
                return Err(fail(f.line, format!("'{taken}' already names a type of {target}")));
            }
            let own = c.generics.len();
            c.generics.extend(f.generics.iter().cloned());
            let params = f.params.iter().map(|p| c.resolve(&p.ty)).collect::<Result<_, _>>()
                .map_err(|m| fail(f.line, m))?;
            let returns = c.resolve(&f.returns).map_err(|m| fail(f.line, m))?;
            c.generics.truncate(own);
            added.push(Added { target: target.clone(), params, returns, method });
        }
    }
    Ok(added)
}

fn same(expected: &Ty, found: &Ty, what: &str) -> Checked {
    if expected == found {
        Ok(())
    } else {
        Err(format!("{what}: expected {expected}, found {found}"))
    }
}

impl<'a> Checker<'a> {
    fn new(globals: &'a Globals<'a>, class: Option<&'a Info<'a>>) -> Self {
        Checker {
            globals,
            class,
            variables: Vec::new(),
            checks: RefCell::default(),
            receivers: RefCell::default(),
            scope_start: 0,
            returns: None,
            result: None,
            in_ensures: false,
            restricted: false,
            no_body: false,
            this: None,
            mutating: false,
            generics: Vec::new(),
            constructing: false,
            captured: 0,
            used: RefCell::default(),
            in_lambda: false,
            allowed: Vec::new(),
            static_of: None,
            line: 1,
        }
    }

    // Written type to Ty, and "?" wraps it in Optional
    fn resolve(&self, t: &Type) -> Result<Ty, String> {
        if t.name.is_empty() {
            return Err("write the type: only a function outside a class may leave it out".into());
        }
        let ty = self.resolve_base(t)?;
        match ty {
            Ty::Void if t.nullable => Err("'Void' cannot be nullable".into()),
            ty if t.nullable => Ok(Ty::Optional(Box::new(ty))),
            ty => Ok(ty),
        }
    }

    // The part before "?": built-in names, generic names, then the program's own
    fn resolve_base(&self, t: &Type) -> Result<Ty, String> {
        if t.name == "function" {
            let params = t.items.iter().map(|i| self.resolve(i)).collect::<Result<_, _>>()?;
            let returns = t.of.as_ref().ok_or("a function type needs 'as'")?;
            return Ok(Ty::Function(params, Box::new(self.resolve(returns)?)));
        }
        if t.name == "Map" {
            let [key, value] = t.items.as_slice() else {
                return Err("write the key and value types: Map of (String, Int)".into());
            };
            let (key, value) = (self.resolve(key)?, self.resolve(value)?);
            if !matches!(key, Ty::Int | Ty::Str | Ty::Char | Ty::Bool | Ty::Enum(_) | Ty::Param(_) | Ty::Sized(_)) {
                return Err(format!("{key} cannot be a Map key"));
            }
            return Ok(Ty::Map(Box::new(key), Box::new(value)));
        }
        if !t.items.is_empty() {
            if t.name != "Tuple" {
                return Err(format!("unknown type '{}'{}", t.name, crate::types::hint(&t.name)));
            }
            if t.items.len() < 2 {
                return Err("a Tuple needs at least two types".into());
            }
            let items = t.items.iter().map(|i| self.resolve(i)).collect::<Result<_, _>>()?;
            return Ok(Ty::Tuple(items));
        }
        match (t.name.as_str(), &t.of) {
            ("Int", None) => Ok(Ty::Int),
            (name, None) if crate::types::limit(name).is_some() => {
                Ok(match crate::types::limit(name) {
                    Some(Limit::UInt64) => Ty::ULong,
                    Some(limit) => Ty::Sized(limit),
                    None => Ty::Void,
                })
            }
            ("Float", None) => Ok(Ty::Float),
            ("Decimal", None) if self.globals.decimal && !self.generics.iter().any(|g| g == "Decimal") => {
                Ok(Ty::Decimal)
            }
            ("Bool", None) => Ok(Ty::Bool),
            ("Char", None) => Ok(Ty::Char),
            ("String", None) => Ok(Ty::Str),
            ("Void", None) => Ok(Ty::Void),
            ("Any", None) => Ok(Ty::Any),
            ("List", None) => Ok(Ty::List),
            (name, None) if self.generics.iter().any(|g| g == name) => {
                Ok(Ty::Param(name.to_string()))
            }
            ("Printable", None) => Ok(Ty::Printable),
            ("Number", None) => Ok(Ty::Number),
            ("Array", Some(inner)) => Ok(Ty::Array(Box::new(self.resolve(inner)?))),
            (name, None)
                if self.globals.classes.contains_key(name)
                    || self.globals.interfaces.contains_key(name) =>
            {
                Ok(Ty::Object(name.to_string()))
            }
            (name, None) if self.globals.enums.contains_key(name) => {
                Ok(Ty::Enum(name.to_string()))
            }
            _ => Err(format!("unknown type '{}'{}", t.name, crate::types::hint(&t.name))),
        }
    }

    fn field_default(&mut self, field: &Field) -> Checked {
        let expected = self.resolve(&field.ty)?;
        if expected == Ty::Void {
            return Err(format!("'{}' cannot be Void", field.name));
        }
        if let Some(default) = &field.default {
            self.check_value(&expected, default, &field.name)?;
        }
        Ok(())
    }

    // Also records the class for the compiler, which has no types of its own
    // The type of "object.name"; also records the object's class
    fn member_class(&self, node: &Expr, object: &Expr) -> Result<&'a Info<'a>, String> {
        let ty = self.type_of(object)?;
        let Ty::Object(name) = &ty else {
            if let Ty::Optional(_) = ty {
                return Err(format!("{ty} has no members until checked; {NULL_HINT}"));
            }
            return Err(format!("{ty} has no members"));
        };
        if self.globals.interfaces.contains_key(name.as_str()) {
            let member = match node {
                Expr::Field(_, member) => member.as_str(),
                _ => "this",
            };
            return Err(format!("'{name}' is an interface and has methods only, not '{member}'"));
        }
        self.globals.owners.borrow_mut().insert(node as *const Expr, name.clone());
        self.globals.classes.get(name.as_str())
            .ok_or_else(|| format!("unknown class '{name}'{}", crate::types::hint(name)))
    }

    // public, or inside the class, or a child using a protected member
    fn private_check(&self, owner: &Class, public: bool, member: &str) -> Checked {
        if public || self.current_class() == Some(owner.name.as_str()) {
            Ok(())
        } else if owner.protected.iter().any(|m| m == member) && self.is_child_of(&owner.name) {
            Ok(())
        } else if owner.protected.iter().any(|m| m == member) {
            Err(format!("'{member}' is protected in '{}': only it and its children", owner.name))
        } else {
            Err(format!("'{member}' is private in '{}'", owner.name))
        }
    }

    // May a value of "found" go where "expected" is wanted? The one rule of
    // assignment, arguments and returns. "expected: T, found: T?" is the null
    // safety error, and gets the hint
    // A child object can go wherever its parent is expected
    fn fits(&self, expected: &Ty, found: &Ty, what: &str) -> Checked {
        // "T?" takes null, a T, or another "T?"
        if let Ty::Optional(inner) = expected {
            return match found {
                Ty::Null => Ok(()),
                Ty::Optional(value) => self.fits(inner, value, what),
                value => self.fits(inner, value, what),
            }
            .map_err(|_| format!("{what}: expected {expected}, found {found}"));
        }
        if let Ty::Optional(value) = found {
            if self.fits(expected, value, what).is_ok() {
                return Err(format!("{what}: expected {expected}, found {found}; {NULL_HINT}"));
            }
        }
        if let (Ty::Tuple(wanted), Ty::Tuple(given)) = (expected, found) {
            if wanted.len() == given.len()
                && wanted.iter().zip(given).all(|(w, g)| self.fits(w, g, what).is_ok())
            {
                return Ok(());
            }
        }
        if *expected == Ty::Any && !matches!(found, Ty::Void | Ty::Null | Ty::Optional(_)) {
            return Ok(());
        }
        if let (Ty::Object(parent), Ty::Object(child)) = (expected, found) {
            // Walk up the parents looking for the class or one of its interfaces
            let mut current = Some(child.as_str());
            while let Some(name) = current {
                let info = self.globals.classes.get(name);
                if name == parent
                    || info.map_or(false, |i| i.interfaces.iter().any(|x| *x == parent.as_str()))
                    || self.globals.interfaces.get(name).map_or(false, |i| i.parents.contains(parent))
                {
                    return Ok(());
                }
                current = self.globals.classes.get(name).and_then(|i| i.def.parent.as_deref());
            }
        }
        same(expected, found, what)
    }

    fn invariant(&mut self, condition: &Expr) -> Checked {
        let found = self.type_of(condition)?;
        same(&Ty::Bool, &found, "invariant")
    }

    fn interface_of(&self, object: &Expr) -> Result<Option<&'a Interface>, String> {
        Ok(match self.type_of(object)? {
            Ty::Object(name) => self.globals.interfaces.get(name.as_str()).copied(),
            _ => None,
        })
    }

    // Checking top-down: "[]", "null", lambdas and enum cases have no full type of
    // their own, so what is expected is passed into them
    // Like "fits", but a literal takes its element type from what is expected
    fn check_value(&self, expected: &Ty, e: &Expr, what: &str) -> Checked {
        if let Expr::Try(inner) = e {
            let made = self.try_value(expected, e, inner)?;
            return self.fits(expected, &made, what);
        }
        if let Some((base, case)) = self.case_of(e, Some(expected))? {
            let made = self.make_case(e, base, case)?;
            return self.fits(expected, &made, what);
        }
        let plain = match expected {
            Ty::Optional(inner) => &**inner,
            other => other,
        };
        if let (Ty::Function(params, _), Expr::Lambda(lambda)) = (plain, e) {
            let made = self.lambda_type(e, lambda, Some(params))?;
            return self.fits(expected, &made, what);
        }
        if let (Ty::Array(element), Expr::Array(items)) = (plain, e) {
            for item in items {
                self.check_value(element, item, what)?;
            }
            return Ok(());
        }
        if let (Ty::Tuple(types), Expr::Tuple(items)) = (plain, e) {
            if types.len() == items.len() {
                for (ty, item) in types.iter().zip(items) {
                    self.check_value(ty, item, what)?;
                }
                return Ok(());
            }
        }
        if let (Ty::Map(key, value), Expr::Map(pairs)) = (plain, e) {
            for (k, v) in pairs {
                self.check_value(key, k, what)?;
                self.check_value(value, v, what)?;
            }
            return Ok(());
        }
        // "[...]" builds a List when a List or "Any" is expected
        if let (Ty::List | Ty::Any, Expr::Array(items)) = (plain, e) {
            for item in items {
                self.check_value(&any_or_null(), item, what)?;
            }
            self.mark(e, "list");
            return Ok(());
        }
        let found = self.type_of(e)?;
        // Storing into a sized type: the value is checked when the program runs
        let limit = match plain {
            Ty::Sized(limit) => Some(*limit),
            Ty::ULong if matches!(decay(found.clone()), Ty::Int | Ty::Optional(_)) => {
                Some(Limit::UInt64)
            }
            _ => None,
        };
        let Some(limit) = limit else {
            return self.fits(expected, &found, what);
        };
        let exact = match (&found, expected) {
            (Ty::Null, Ty::Optional(_)) => true,
            (Ty::Optional(value), Ty::Optional(_)) => {
                **value == base(limit) || (limit == Limit::UInt64 && **value == Ty::Int)
            }
            (value, _) => *value == base(limit) || (limit == Limit::UInt64 && *value == Ty::Int),
        };
        if !exact {
            return Err(format!("{what}: expected {expected}, found {found}"));
        }
        // A wrong literal is known right away
        if let Expr::Int(v) = e {
            limit.fit(Value::Int(*v))?;
        }
        self.globals.narrows.borrow_mut().insert(e as *const Expr, limit);
        Ok(())
    }

    // The contents of another object's array cannot be changed either
    fn check_mutable(&self, array: &Expr) -> Checked {
        match array {
            Expr::Field(object, _) => self.check_owner(object),
            Expr::Index(inner, _) => self.check_mutable(inner),
            Expr::Safe(object, body) if matches!(**body, Expr::Field(..)) => {
                self.check_owner(object)
            }
            Expr::SelfRef if self.this.is_some() && !self.mutating => {
                Err("'self' can only be changed in a 'mutating' method".into())
            }
            Expr::It => {
                let receiver = self.receivers.borrow().last().map(|(_, e)| e.clone());
                receiver.map_or(Ok(()), |e| self.check_mutable(&e))
            }
            _ => Ok(()),
        }
    }

    // A struct is a value: a field may only be changed through the variable that holds it
    // Is this "p.x" where "p" is a variable holding a struct? Marks it if so
    fn struct_field(&self, target: &Expr) -> Result<bool, String> {
        let Expr::Field(object, name) = target else {
            return Ok(false);
        };
        // "self.x" follows the rules of a record
        if **object == Expr::SelfRef {
            return Ok(false);
        }
        let held = |object: &Expr| match self.type_of(object) {
            Ok(Ty::Object(class)) => self.globals.classes.get(class.as_str())
                .filter(|info| info.def.struct_),
            _ => None,
        };
        let Some(info) = held(object) else {
            // "a.b.x", "items[0].x": the struct is not in a variable of its own
            return Ok(false);
        };
        let plain = matches!(&**object, Expr::Name(n) if self.position(n).map_or(false, |i| {
            matches!(self.variables[i].ty, Ty::Object(_))
        }));
        if !plain {
            return Err(format!(
                "a field of a struct changes through a variable of type '{}': take a copy, \
                 change it, and put it back", info.def.name
            ));
        }
        if info.field(name).is_none() {
            return Err(format!("no field '{name}' in '{}'", info.def.name));
        }
        Ok(true)
    }

    fn check_record(&self, object: &Expr) -> Checked {
        if let (false, Expr::SelfRef, Some(class)) = (self.constructing, object, self.class) {
            if class.def.record {
                return Err(if class.def.struct_ {
                    "a method cannot change its struct; change a copy: var next = self;".into()
                } else {
                    "a record cannot be changed; make a new one".into()
                });
            }
        }
        Ok(())
    }

    // Records are written out by their fields; other objects have no text form
    fn printable(&self, ty: &Ty) -> bool {
        match ty {
            // A collection can be written out when what it holds can
            Ty::Array(inner) | Ty::Optional(inner) => self.printable(inner),
            Ty::Map(key, value) => self.printable(key) && self.printable(value),
            Ty::Tuple(items) => items.iter().all(|t| self.printable(t)),
            Ty::Function(..) | Ty::Void => false,
            Ty::Object(name) => {
                self.globals.classes.get(name.as_str()).map_or(false, |c| c.def.record)
            }
            _ => true,
        }
    }

    // The note for the compiler about what a node turned out to be
    // Records that "value.name" is a built-in of this kind of value
    fn mark(&self, node: &Expr, owner: &str) {
        self.globals.owners.borrow_mut().insert(node as *const Expr, owner.into());
    }

    // A call of a "native" function: like any other, plus the two library types
    fn native_call(&self, f: &Function, args: &[Arg]) -> Result<Ty, String> {
        let mut number: Option<Ty> = None;
        for (param, given) in f.params.iter().zip(order_args(f, args)?) {
            let value = given
                .ok_or_else(|| format!("missing argument '{}' for '{}'", param.name, f.name))?;
            let what = format!("argument '{}' of '{}'", param.name, f.name);
            match self.resolve(&param.ty)? {
                Ty::Printable => match self.type_of(value)? {
                    // What "Any" holds is only known when the program runs
                    Ty::Optional(inner) if *inner == Ty::Any => {}
                    found @ Ty::Optional(_) => {
                        return Err(format!("{found} cannot be printed; {NULL_HINT}"));
                    }
                    found if found == Ty::Null
                        || !self.printable(&found) => {
                        return Err("this value cannot be printed".into());
                    }
                    _ => {}
                },
                Ty::Number => match &number {
                    Some(first) => self.check_value(first, value, &what)?,
                    None => match self.type_of(value)? {
                        found @ (Ty::Int | Ty::Float) => number = Some(found),
                        found => return Err(format!("{what}: needs a number, found {found}")),
                    },
                },
                expected => self.check_value(&expected, value, &what)?,
            }
        }
        match self.resolve(&f.returns)? {
            Ty::Number => number.ok_or_else(|| "internal error: no number".into()),
            other => Ok(other),
        }
    }

    // Errors are checked: each one must be caught or declared by the function
    fn may_throw(&self, errors: &[String], what: &str) -> Checked {
        let missing = errors.iter()
            .find(|e| !covered(&self.globals.classes, e, &self.allowed));
        match missing {
            None => Ok(()),
            Some(e) => Err(format!(
                "{what} can throw {e}: use try ... catch e as {e}, \
                 or write 'throws {e}' after the return type"
            )),
        }
    }

    fn is_error(&self, ty: &Ty) -> Checked {
        self.fits(&Ty::Object("Error".into()), ty, "only an Error can be thrown")
    }

    // Is this a call of a function value, not of a declared function?
    fn is_enum_from(&self, callee: &Expr) -> bool {
        matches!(callee, Expr::Field(object, name) if name == "from"
            && self.type_name(object).map_or(false, |o| self.globals.enums.contains_key(o)))
    }

    fn is_value_call(&self, callee: &Expr) -> bool {
        match callee {
            Expr::Name(name) => self.position(name).is_some(),
            Expr::Field(object, name) if **object != Expr::Super => {
                if self.type_name(object).is_some() {
                    return false;
                }
                let Ok(Ty::Object(class)) = self.type_of(object) else {
                    return false;
                };
                self.globals.classes.get(class.as_str())
                    .map_or(false, |i| i.field(name).is_some() && i.slot(name).is_none())
            }
            Expr::Call(..) | Expr::Index(..) | Expr::Slice(..) | Expr::Lambda(_) => true,
            _ => false,
        }
    }

    // A new Checker for the body, which starts with copies of the outer variables.
    // Those below "captured" are the outer ones; the ones it reads are recorded so
    // the compiler knows what to copy into the function value
    // A function value sees copies of the variables around it
    // "known" are the types the place that takes the function gives its names
    fn lambda_type(&self, node: &Expr, lambda: &Lambda, known: Option<&[Ty]>) -> Result<Ty, String> {
        // In an "open" constructor "self" is not ready to be kept
        let class = self.class.filter(|_| !self.restricted);
        let mut c = Checker::new(self.globals, class);
        c.static_of = self.static_of;
        c.this = self.this.clone();
        c.generics = self.generics.clone();
        c.line = lambda.line;
        c.in_lambda = true;
        c.variables = self.variables.iter()
            .map(|v| Variable {
                name: v.name.clone(), ty: v.ty.clone(), narrowed: v.narrowed.clone(), constant: v.constant,
            })
            .collect();
        c.captured = c.variables.len();
        c.scope_start = c.captured;
        let mut params = Vec::new();
        // A local function sees itself, without capturing it
        if let Some(name) = &lambda.name {
            let params = lambda.params.iter().map(|p| c.resolve(&p.ty)).collect::<Result<Vec<_>, _>>()?;
            let returns = lambda.returns.as_ref().map(|t| c.resolve(t)).transpose()?;
            let own = Ty::Function(params, Box::new(returns.unwrap_or(Ty::Void)));
            c.declare(name, own)?;
        }
        let mut found = Vec::new(); // The types that were not written
        for (number, p) in lambda.params.iter().enumerate() {
            let ty = if p.ty.name.is_empty() {
                let ty = known.and_then(|k| k.get(number)).cloned()
                    .ok_or_else(|| format!("write the type: {} as ...", p.name))?;
                found.push(ty.to_string());
                ty
            } else {
                c.resolve(&p.ty)?
            };
            c.declare(&p.name, ty.clone())?;
            params.push(ty);
        }
        let declared = lambda.returns.as_ref().map(|t| c.resolve(t)).transpose()?;
        let returns = match (&lambda.arrow, declared) {
            (Some(value), Some(Ty::Void)) => {
                c.type_of(value)?;
                Ty::Void
            }
            (Some(value), Some(expected)) => {
                c.check_value(&expected, value, "function value")?;
                expected
            }
            (Some(value), None) => match c.type_of(value)? {
                Ty::Null => return Err("write what the function returns: as T? => null".into()),
                found => found,
            },
            (None, declared) => {
                let returns = declared.ok_or("a function value needs 'as'")?;
                c.returns = Some(returns.clone());
                c.block(&lambda.body)?;
                if returns != Ty::Void && !always_returns(&lambda.body) {
                    return Err("not every path in this function value returns".into());
                }
                returns
            }
        };
        let used = c.used.take();
        for name in &used {
            self.lookup(name)?; // A function value around this one needs it too
        }
        self.mark(node, &format!("captures:{}|{}", used.join(","), found.join(";")));
        Ok(Ty::Function(params, Box::new(returns)))
    }

    // "inferring" is the chain being worked out; meeting a name again is recursion
    // What a copy with no "as" returns: its body is read now if need be
    fn returned_by(&self, f: &Function) -> Result<Ty, String> {
        if let Some(known) = self.globals.inferred.borrow().get(&f.name) {
            return Ok(known.clone());
        }
        let name = f.name.split('#').next().unwrap_or(&f.name);
        if self.globals.inferring.borrow().iter().any(|(n, _)| *n == f.name) {
            return Err(format!("'{name}' calls itself: write what it returns, as ..."));
        }
        let f = self.globals.functions.get(f.name.as_str()).copied().ok_or("no function")?;
        let mut c = Checker::new(self.globals, None);
        c.function(f, false).map_err(|m| {
            let note = self.globals.notes.get(&f.name).map_or("", String::as_str);
            format!("{m}{note}")
        })?;
        let found = self.globals.inferred.borrow().get(&f.name).cloned();
        found.ok_or_else(|| format!("write what '{name}' returns"))
    }

    // The request for templates.rs (see that file)
    // The types a call gives to a template. The "error" returned only stops
    // the check: the copy is made and everything is checked again
    fn ask_copy(&self, callee: &Expr, name: &str, args: &[Arg]) -> Result<String, String> {
        let f = self.globals.templates[name];
        let ordered = order_args(f, args)?;
        let mut signature = Checker::new(self.globals, None);
        signature.generics = f.generics.clone();
        let mut bound = HashMap::new(); // Generic names
        let mut types = Vec::new();
        for (param, given) in f.params.iter().zip(&ordered) {
            let Some(value) = given else {
                if param.default.is_some() {
                    continue;
                }
                return Err(format!("missing argument '{}' for '{name}'", param.name));
            };
            if param.ty.name.is_empty() {
                let found = self.type_of(value)?;
                if found == Ty::Null {
                    return Err(format!("'null' does not say what '{}' of '{name}' is", param.name));
                }
                types.push((param.name.clone(), written_type(&found)));
                continue;
            }
            let ty = signature.resolve(&param.ty)?;
            if mentions(&ty) && **value != Expr::Null {
                let found = self.argument_type(value, &ty, &bound)?;
                unify(&ty, &found, &mut bound);
            }
        }
        for generic in &f.generics {
            let found = bound.get(generic)
                .ok_or_else(|| format!("cannot tell what '{generic}' is in this call of '{name}'"))?;
            for (_, wanted) in f.bounds.iter().filter(|(g, _)| g == generic) {
                if !self.is_one(found, wanted)? {
                    return Err(format!("'{name}' needs {generic} to be {wanted}; {found} is not"));
                }
            }
            types.push((generic.clone(), written_type(found)));
        }
        let node = callee as *const Expr;
        let mut requests = self.globals.requests.borrow_mut();
        if !requests.iter().any(|r| r.node == node) {
            requests.push(Request { node, template: name.to_string(), types, line: self.line });
        }
        Ok(format!("the types of this call of '{name}' are not known yet"))
    }

    fn requests_channel_loop(&self, items: &Expr) {
        let node = items as *const Expr;
        let mut requests = self.globals.requests.borrow_mut();
        if !requests.iter().any(|r| r.node == node) {
            let template = crate::templates::CHANNEL_LOOP.into();
            requests.push(Request { node, template, types: Vec::new(), line: self.line });
        }
    }

    // The meaning of a constraint "T as Comparable"
    // Is a value of type "ty" allowed where "of T as wanted" asks?
    fn is_one(&self, ty: &Ty, wanted: &str) -> Result<bool, String> {
        let number = matches!(ty, Ty::Int | Ty::Float | Ty::Decimal | Ty::ULong | Ty::Sized(_));
        Ok(match wanted {
            "Number" => number,
            "Comparable" => number || matches!(ty, Ty::Str | Ty::Char),
            _ => {
                let class = self.globals.classes.get(wanted);
                if class.is_none() && !self.globals.interfaces.contains_key(wanted) {
                    return Err(format!("'{wanted}' is not 'Number', 'Comparable', a class or an interface"));
                }
                let Ty::Object(name) = ty else {
                    return Ok(false);
                };
                let mut current = Some(name.as_str());
                let mut found = name == wanted;
                while let Some(info) = current.and_then(|n| self.globals.classes.get(n)) {
                    found |= info.def.name == wanted
                        || info.def.implements.iter().any(|i| i == wanted);
                    current = info.def.parent.as_deref();
                }
                found
            }
        })
    }

    // The type of an argument of a generic call, given what is known so far
    fn argument_type(&self, value: &Expr, param: &Ty, types: &HashMap<String, Ty>) -> Result<Ty, String> {
        if let (Ty::Function(params, _), Expr::Lambda(lambda)) = (param, value) {
            let known: Vec<Ty> = params.iter().map(|p| substitute(p, types)).collect();
            return self.lambda_type(value, lambda, Some(&known));
        }
        self.type_of(value)
    }

    // One piece of code serves all types: T is found from the arguments, checked,
    // and put into the result type
    // A call of "function f of T": T is read off the arguments
    fn generic_call(&self, f: &Function, args: &[Arg]) -> Result<Ty, String> {
        let mut signature = Checker::new(self.globals, None);
        signature.generics = f.generics.clone();
        let ordered = order_args(f, args)?;
        let mut params = Vec::new();
        let mut types = HashMap::new();
        // A function value with unwritten parameter types needs T first, so it
        // is read after the other arguments, wherever it is written
        let mut later = Vec::new();
        for (param, given) in f.params.iter().zip(&ordered) {
            let ty = signature.resolve(&param.ty)?;
            let value = given
                .ok_or_else(|| format!("missing argument '{}' for '{}'", param.name, f.name))?;
            if mentions(&ty) {
                let untyped = matches!(value, Expr::Lambda(l) if l.params.iter().any(|p| p.ty.name.is_empty()));
                if untyped {
                    later.push((ty.clone(), value));
                } else if *value != Expr::Null {
                    let found = self.argument_type(value, &ty, &types)?;
                    unify(&ty, &found, &mut types);
                }
            }
            params.push((ty, value, &param.name));
        }
        // Of those, first one whose parameter types are all known by now
        while !later.is_empty() {
            let ready = later.iter().position(|(ty, _)| match ty {
                Ty::Function(given, _) => given.iter().all(|p| !mentions(&substitute(p, &types))),
                _ => true,
            });
            let (ty, value) = later.remove(ready.unwrap_or(0));
            let found = self.argument_type(value, &ty, &types)?;
            unify(&ty, &found, &mut types);
        }
        if let Some(name) = f.generics.iter().find(|g| !types.contains_key(*g)) {
            return Err(format!("cannot tell what '{name}' is in this call of '{}'", f.name));
        }
        for (ty, value, name) in params {
            let what = format!("argument '{name}' of '{}'", f.name);
            self.check_value(&substitute(&ty, &types), value, &what)?;
        }
        Ok(substitute(&signature.resolve(&f.returns)?, &types))
    }

    // Is this "value.name(...)" on a String or an array?
    fn is_added_call(&self, callee: &Expr) -> bool {
        match callee {
            Expr::Field(object, _) => {
                self.type_name(object).is_none()
                    && matches!(self.type_of(object), Ok(Ty::Str | Ty::Char | Ty::Float | Ty::Decimal | Ty::Array(_) | Ty::List | Ty::Map(..)))
            }
            _ => false,
        }
    }

    // Picks the "extend" method for this receiver. A program's own method wins over
    // the library's for its code, and the library keeps seeing its own
    // A call of a method that "extend" added
    fn added_call(&self, callee: &Expr, args: &[Arg]) -> Result<Ty, String> {
        let Expr::Field(object, name) = callee else {
            return Err("this cannot be called".into());
        };
        let receiver = self.type_of(object)?;
        let mut types = HashMap::new();
        match &receiver {
            Ty::Array(element) => {
                types.insert("T".to_string(), (**element).clone());
            }
            Ty::Map(key, value) => {
                types.insert("K".to_string(), (**key).clone());
                types.insert("V".to_string(), (**value).clone());
            }
            _ => {}
        }
        let generic = Ty::Array(Box::new(Ty::Param("T".into())));
        // The library keeps seeing its own methods
        let here = self.line / STRIDE >= LIBRARY;
        let (number, added) = self.globals.added.iter().enumerate()
            .filter(|(_, a)| {
                a.method.function.name == *name
                    && (a.target == receiver
                        // Reading methods and "sort" keep the elements as they are
                        || (a.target == decay_elements(&receiver)
                            && (!a.method.mutating || *name == "sort"))
                        || (a.target == generic && matches!(receiver, Ty::Array(_)))
                        || matches!((&a.target, &receiver), (Ty::Map(..), Ty::Map(..))))
            })
            .min_by_key(|(_, a)| (a.method.function.line / STRIDE >= LIBRARY) != here)
            .ok_or_else(|| format!("{receiver} has no method '{name}'"))?;
        if added.method.mutating {
            self.check_mutable(object)?;
        }
        let f = &added.method.function;
        self.may_throw(&errors_of(f), &format!("'{name}'"))?;
        let ordered = order_args(f, args)?;
        // The method's own names are read off the arguments
        for (ty, given) in added.params.iter().zip(&ordered) {
            if let Some(value) = given {
                if mentions(ty) && **value != Expr::Null && !f.generics.is_empty() {
                    let ty = substitute(ty, &types);
                    if mentions(&ty) {
                        let found = self.argument_type(value, &ty, &types)?;
                        unify(&ty, &found, &mut types);
                    }
                }
            }
        }
        if let Some(name) = f.generics.iter().find(|g| !types.contains_key(*g)) {
            return Err(format!("cannot tell what '{name}' is in this call of '{}'", f.name));
        }
        for ((param, ty), given) in f.params.iter().zip(&added.params).zip(ordered) {
            match given {
                Some(value) => {
                    let what = format!("argument '{}' of '{name}'", param.name);
                    self.check_value(&substitute(ty, &types), value, &what)?;
                }
                None if param.default.is_some() => {}
                None => return Err(format!("missing argument '{}' for '{name}'", param.name)),
            }
        }
        self.mark(callee, &format!("added:{number}"));
        Ok(substitute(&added.returns, &types))
    }

    // Arrays are not constants: their items could still be changed
    // A constant has a literal value and never changes
    fn constant(&mut self, field: &Field) -> Checked {
        let fixed = field.default.as_ref()
            .map_or(false, |v| is_constant(v) && !matches!(v, Expr::Array(_)));
        if !fixed {
            return Err("a constant needs a single fixed value".into());
        }
        self.field_default(field)
    }

    fn is_constant_target(&self, target: &Expr) -> bool {
        match target {
            Expr::Name(name) => {
                self.lookup(name).is_err() && self.globals.consts.contains_key(name.as_str())
            }
            Expr::Field(object, name) => self.type_name(object)
                .and_then(|owner| self.globals.classes.get(owner))
                .map_or(false, |info| {
                    info.def.statics.iter().any(|f| f.constant && f.name == *name)
                }),
            _ => false,
        }
    }

    fn current_class(&self) -> Option<&'a str> {
        self.class.map(|c| c.def.name.as_str()).or(self.static_of)
    }

    fn is_child_of(&self, parent: &str) -> bool {
        let mut next = self.current_class();
        while let Some(name) = next {
            if name == parent {
                return true;
            }
            next = self.globals.classes.get(name).and_then(|c| c.def.parent.as_deref());
        }
        false
    }

    // "o.x" may be a property: then it is a call of "get#x" or "set#x"; None: a plain field
    // Is this "value.name" where "name" is a property? Marks it, and gives its
    // type. "writing" asks for the one that sets it
    fn property(&self, node: &Expr, writing: bool) -> Result<Option<Ty>, String> {
        let Expr::Field(object, name) = node else {
            return Ok(None);
        };
        if self.type_name(object).is_some() {
            return Ok(None);
        }
        let class = if **object == Expr::SelfRef && self.this.is_none() {
            self.class
        } else {
            match self.type_of(object) {
                Ok(Ty::Object(class)) => self.globals.classes.get(class.as_str()),
                _ => None,
            }
        };
        let Some(class) = class.filter(|c| c.field(name).is_none()) else {
            return Ok(None);
        };
        let (get, set) = (format!("get#{name}"), format!("set#{name}"));
        let (getter, setter) = (class.slot(&get), class.slot(&set));
        let Some((_, any)) = getter.or(setter) else {
            return Ok(None);
        };
        let Some((_, slot)) = (if writing { setter } else { getter }) else {
            return Err(if writing {
                format!("'{name}' of '{}' cannot be set", class.def.name)
            } else {
                format!("'{name}' of '{}' can only be set", any.owner.name)
            });
        };
        if **object == Expr::Super {
            return Err("write 'self' to reach a property".into());
        }
        let wanted = if writing { &set } else { &get };
        if !slot.method.public && self.current_class() != Some(slot.owner.name.as_str()) {
            if slot.owner.protected.iter().any(|m| m == wanted) {
                if !self.is_child_of(&slot.owner.name) {
                    return Err(format!("'{name}' is protected in '{}'", slot.owner.name));
                }
            } else {
                let what = if writing && getter.is_some() { "setting " } else { "" };
                return Err(format!("{what}'{name}' is private in '{}'", slot.owner.name));
            }
        }
        let f = &slot.root.function;
        let written = if writing { &f.params[0].ty } else { &f.returns };
        let ty = self.resolve(written)?;
        self.mark(node, &format!("prop:{}", class.def.name));
        Ok(Some(ty))
    }

    // Fields are changed only by their own class, so its invariants can be trusted
    // A field changes only through "self", a static only inside its class
    fn check_owner(&self, object: &Expr) -> Checked {
        if self.in_lambda && *object == Expr::SelfRef {
            return Err("a function value cannot change 'self'".into());
        }
        let own_static = self.type_name(object).map_or(false, |n| self.current_class() == Some(n));
        if *object == Expr::SelfRef || own_static {
            Ok(())
        } else {
            Err("only the owner can change this (use 'self', or be inside the class)".into())
        }
    }

    // A variable of the same name wins over the class or enum
    // Is "object" the name of a class or an enum (and not of a variable)?
    fn type_name<'e>(&self, object: &'e Expr) -> Option<&'e str> {
        let Expr::Name(name) = object else {
            return None;
        };
        let known = self.globals.classes.contains_key(name.as_str())
            || self.globals.enums.contains_key(name.as_str());
        (known && self.lookup(name).is_err()).then_some(name.as_str())
    }

    // "Color.Red" or "Human.counter"
    fn type_member(&self, node: &Expr, owner: &str, name: &str) -> Result<Ty, String> {
        let kind;
        let ty = if let Some(e) = self.globals.enums.get(owner) {
            if !e.members.iter().any(|(m, _)| m == name) {
                return Err(format!("'{owner}' has no value '{name}'"));
            }
            kind = "enum";
            Ty::Enum(owner.to_string())
        } else {
            let class = self.globals.classes[owner].def;
            let field = class.statics.iter().find(|f| f.name == name)
                .ok_or_else(|| format!("'{owner}' has no static '{name}'"))?;
            self.private_check(class, field.public, name)?;
            kind = "static";
            self.resolve(&field.ty)?
        };
        self.globals.owners.borrow_mut()
            .insert(node as *const Expr, format!("{kind}:{owner}"));
        Ok(ty)
    }

    // Shared by the statement and the value forms of "match": each pattern fits
    // the subject, none repeats, and without "else" every value is covered
    // Checks the cases against the type matched on; gives the names each binds
    fn match_patterns(
        &self,
        subject: &Expr,
        arms: &[&Arm],
        has_else: bool,
    ) -> Result<Vec<Vec<(String, Ty)>>, String> {
        let subject = self.type_of(subject)?;
        if let Ty::Optional(_) = subject {
            return Err(format!("'match' does not work on {subject}; {NULL_HINT}"));
        }
        let data = self.data_enum(&subject);
        // With question patterns only, any type can be matched
        let asked = arms.iter().all(|a| a.patterns.iter().all(|p| matches!(p, Pattern::Test(_))));
        if data.is_none()
            && !asked
            && !matches!(subject, Ty::Int | Ty::Str | Ty::Char | Ty::Bool | Ty::Enum(_))
        {
            return Err(format!("'match' does not work on {subject}"));
        }
        let mut seen: Vec<&Expr> = Vec::new();
        let mut taken: Vec<&str> = Vec::new(); // Cases of a data enum
        let mut bound = Vec::new(); // What each arm's pattern names
        for arm in arms {
            let mut names = Vec::new();
            for pattern in &arm.patterns {
                if let Pattern::Test(question) = pattern {
                    // "#subject" stands for the value matched on
                    let mut inner = self.with_bindings(&[("#subject".into(), subject.clone())]);
                    inner.line = self.line;
                    inner.check_value(&Ty::Bool, question, "case")?;
                    continue;
                }
                if let Some(info) = data {
                    let Pattern::Value(value) = pattern else {
                        return Err("a range case needs an Int".into());
                    };
                    let (case, binds) = self.case_pattern(info, value)?;
                    if !binds.is_empty() && arm.patterns.len() > 1 {
                        return Err("a case that names values stands alone".into());
                    }
                    names = binds;
                    if taken.contains(&case) {
                        return Err("this case is written twice".into());
                    }
                    if arm.guard.is_none() {
                        taken.push(case);
                    }
                    continue;
                }
                match pattern {
                    Pattern::Value(value) => {
                        self.check_pattern(&subject, value)?;
                        if seen.contains(&value) {
                            return Err("this case is written twice".into());
                        }
                        // A "when" may be false, so that value is not yet covered
                        if arm.guard.is_none() {
                            seen.push(value);
                        }
                    }
                    Pattern::Test(_) => {}
                    Pattern::Range(from, to) => {
                        if !matches!(subject, Ty::Int | Ty::Char) {
                            return Err("a range case needs an Int or a Char".into());
                        }
                        self.check_pattern(&subject, from)?;
                        self.check_pattern(&subject, to)?;
                    }
                }
            }
            bound.push(names);
        }

        // Without "else", every possible value must have a case
        if !has_else {
            let has = |wanted: &Expr| seen.iter().any(|v| **v == *wanted);
            match &subject {
                _ if data.is_some() => {
                    let info = data.ok_or("no enum")?;
                    if let Some(case) = info.def.cases.iter().find(|c| !taken.contains(&c.as_str())) {
                        return Err(format!(
                            "'match' misses {} (add the case, or 'else')",
                            short_case(case)
                        ));
                    }
                }
                Ty::Bool => {
                    if !has(&Expr::Bool(true)) || !has(&Expr::Bool(false)) {
                        return Err("'match' must cover true and false, or add 'else'".into());
                    }
                }
                Ty::Enum(name) => {
                    for (member, _) in &self.globals.enums[name.as_str()].members {
                        let owner = Box::new(Expr::Name(name.clone()));
                        if !has(&Expr::Field(owner, member.clone())) {
                            return Err(format!(
                                "'match' misses {name}.{member} (add the case, or 'else')"
                            ));
                        }
                    }
                }
                _ => return Err(format!("'match' on {subject} needs 'else'")),
            }
        }
        Ok(bound)
    }

    // The type of a match used as a value: all cases agree, and a null case makes it "T?"
    fn match_type(
        &self,
        subject: &Expr,
        arms: &[Arm],
        otherwise: Option<&Expr>,
    ) -> Result<Ty, String> {
        let written: Vec<&Arm> = arms.iter().collect();
        let bound = self.match_patterns(subject, &written, otherwise.is_some())?;
        // Each arm sees the names of its own pattern
        let inside: Vec<Option<Checker>> = bound.iter()
            .map(|names| (!names.is_empty()).then(|| self.with_bindings(names)))
            .collect();
        for (arm, inner) in arms.iter().zip(&inside) {
            if let Some(guard) = &arm.guard {
                let found = inner.as_ref().unwrap_or(self).type_of(guard)?;
                same(&Ty::Bool, &found, "when")?;
            }
        }

        // The first case that is not "null" gives the type; any null makes it "T?"
        let values: Vec<&Expr> = arms.iter().map(|arm| &arm.value).chain(otherwise).collect();
        let mut base = None;
        let mut nullable = false;
        let checker = |at: usize| inside.get(at).and_then(Option::as_ref).unwrap_or(self);
        for (at, value) in values.iter().enumerate() {
            if **value == Expr::Null {
                nullable = true;
                continue;
            }
            let found = match checker(at).type_of(value)? {
                Ty::Optional(inner) => {
                    nullable = true;
                    *inner
                }
                other => other,
            };
            base.get_or_insert(found);
        }
        let base = base.ok_or("'match' needs a case that is not null")?;
        if base == Ty::Void {
            return Err("a 'case' must give a value".into());
        }
        let result = if nullable { Ty::Optional(Box::new(base)) } else { base };
        for (at, value) in values.into_iter().enumerate() {
            checker(at).check_value(&result, value, "case")?;
        }
        Ok(result)
    }

    // Turns a thrown error into a value: "Result.Ok" or "Result.Failed"
    // "try f()" where a "Result of T" goes: f may throw, and gives a T
    fn try_value(&self, expected: &Ty, e: &Expr, inner: &Expr) -> Result<Ty, String> {
        let wanted = match expected {
            Ty::Optional(inner) => self.data_enum(inner),
            other => self.data_enum(other),
        };
        let Some(base) = wanted.filter(|i| i.def.name.starts_with("Result of ")) else {
            return Err("'try' gives a Result of ...: write that type".into());
        };
        let ok = &self.globals.classes[base.def.cases[0].as_str()];
        let value = decay(self.resolve(&ok.fields[0].0.ty)?);
        let mut c = self.with_bindings(&[]);
        c.allowed.push("Error".into());
        c.check_value(&value, inner, "try")?;
        self.used.borrow_mut().extend(c.used.take());
        self.mark(e, &format!("try:{}", base.def.name));
        Ok(Ty::Object(base.def.name.clone()))
    }

    // A copy of the whole checker state plus some names, for one arm or one "try"
    // A checker for one arm, which also sees what its pattern names
    fn with_bindings(&self, names: &[(String, Ty)]) -> Checker<'a> {
        let mut c = Checker::new(self.globals, self.class);
        c.variables = self.variables.iter()
            .map(|v| Variable {
                name: v.name.clone(), ty: v.ty.clone(), narrowed: v.narrowed.clone(), constant: v.constant,
            })
            .collect();
        for (name, ty) in names {
            c.variables.push(Variable {
                name: name.clone(), ty: ty.clone(), narrowed: RefCell::default(), constant: false,
            });
        }
        c.scope_start = c.variables.len();
        c.receivers = RefCell::new(self.receivers.borrow().clone());
        c.returns = self.returns.clone();
        c.result = self.result.clone();
        c.in_ensures = self.in_ensures;
        c.static_of = self.static_of;
        c.restricted = self.restricted;
        c.this = self.this.clone();
        c.mutating = self.mutating;
        c.generics = self.generics.clone();
        c.constructing = self.constructing;
        c.captured = self.captured;
        c.used = RefCell::new(Vec::new());
        c.in_lambda = self.in_lambda;
        c.allowed = self.allowed.clone();
        c.line = self.line;
        c
    }

    // The enum with data that a value of this type is of
    fn data_enum(&self, ty: &Ty) -> Option<&'a Info<'a>> {
        let Ty::Object(name) = ty else {
            return None;
        };
        self.globals.classes.get(name.as_str()).filter(|i| !i.def.cases.is_empty())
    }

    // "Ok(value)", "Result.Ok(value)" or "Shape.Empty" against the enum matched
    // on: the case's class, and what each name in it stands for
    fn case_pattern(
        &self,
        info: &'a Info<'a>,
        value: &Expr,
    ) -> Result<(&'a str, Vec<(String, Ty)>), String> {
        let (head, args) = match value {
            Expr::Call(callee, args) => (&**callee, Some(args)),
            other => (other, None),
        };
        let name = match head {
            Expr::Name(name) => name,
            Expr::Field(owner, name) if matches!(
                &**owner,
                Expr::Name(o) if *o == info.def.name || info.def.name.starts_with(&format!("{o} of "))
            ) => name,
            _ => return Err(format!("write a case of '{}'", info.def.name)),
        };
        let case = info.def.cases.iter()
            .find(|c| short_case(c).rsplit('.').next() == Some(name.as_str()))
            .ok_or_else(|| format!("'{}' has no case '{name}'", info.def.name))?;
        let class = &self.globals.classes[case.as_str()];
        self.mark(value, &format!("case:{case}"));
        let mut names = Vec::new();
        if let Some(args) = args {
            if args.len() != class.fields.len() {
                return Err(format!("'{name}' has {} value(s)", class.fields.len()));
            }
            for (arg, (field, _)) in args.iter().zip(&class.fields) {
                let (None, Expr::Name(bound)) = (&arg.name, &arg.value) else {
                    return Err("write a name for each value of the case, or '_'".into());
                };
                if names.iter().any(|(n, _)| n == bound) {
                    return Err(format!("'{bound}' is written twice"));
                }
                if bound != "_" {
                    names.push((bound.clone(), decay(self.resolve(&field.ty)?)));
                }
            }
        }
        Ok((case.as_str(), names))
    }

    // Is this expression building a case of an enum with data? None: something else
    // The case class that "Enum.Case" or "Enum.Case(...)" makes, if it is one.
    // For a generic enum, "expected" says which "Enum of T" it is
    fn case_of(
        &self,
        e: &Expr,
        expected: Option<&Ty>,
    ) -> Result<Option<(&'a Info<'a>, &'a Info<'a>)>, String> {
        let head = match e {
            Expr::Call(callee, _) => &**callee,
            other => other,
        };
        let Expr::Field(owner, name) = head else {
            return Ok(None);
        };
        let Expr::Name(owner) = &**owner else {
            return Ok(None);
        };
        if self.position(owner).is_some() {
            return Ok(None);
        }
        let generic = format!("{owner} of ");
        let wanted = expected.and_then(|t| match t {
            Ty::Optional(inner) => self.data_enum(inner),
            other => self.data_enum(other),
        });
        let base = match wanted.filter(|i| i.def.name == *owner || i.def.name.starts_with(&generic)) {
            Some(base) => base,
            None => match self.data_enum(&Ty::Object(owner.clone())) {
                Some(base) => base,
                None if owner == "Result" && !self.globals.classes.contains_key("Result")
                    || self.globals.classes.values()
                        .any(|i| !i.def.cases.is_empty() && i.def.name.starts_with(&generic)) =>
                {
                    return Err(format!(
                        "which '{owner}' is this? Write the type: var x as {owner} of ... = {owner}.{name}(...);"
                    ));
                }
                None => return Ok(None),
            },
        };
        let Some(case) = base.def.cases.iter()
            .find(|c| short_case(c).rsplit('.').next() == Some(name.as_str()))
        else {
            // A static method or constant of the enum
            return Ok(None);
        };
        Ok(Some((base, &self.globals.classes[case.as_str()])))
    }

    // Checks what a case is given; the value is of the enum's type
    fn make_case(&self, e: &Expr, base: &'a Info<'a>, case: &'a Info<'a>) -> Result<Ty, String> {
        let none = Vec::new();
        let args = match e {
            Expr::Call(_, args) => args,
            _ => &none,
        };
        match case.constructor() {
            Some(m) => self.arguments(&m.function, args)?,
            None => return Err("internal error: a case without a constructor".into()),
        }
        self.mark(e, &format!("case:{}", case.def.name));
        Ok(Ty::Object(base.def.name.clone()))
    }

    // A case is a literal, an enum value or a constant
    // The type a range counts in: both ends Int, or both Char. The step is an Int
    fn range_type(&self, from: &Expr, to: &Expr, step: Option<&Expr>) -> Result<Ty, String> {
        let first = self.type_of(from)?;
        let wanted = if first == Ty::Char { Ty::Char } else { Ty::Int };
        same(&wanted, &first, "range")?;
        same(&wanted, &self.type_of(to)?, "range")?;
        if let Some(step) = step {
            same(&Ty::Int, &self.type_of(step)?, "step")?;
        }
        Ok(wanted)
    }

    fn check_pattern(&self, subject: &Ty, value: &Expr) -> Checked {
        let fixed = match value {
            Expr::Int(_) | Expr::Str(_) | Expr::Char(_) | Expr::Bool(_) => true,
            Expr::Unary(UnaryOp::Neg | UnaryOp::Plus, inner) => matches!(**inner, Expr::Int(_)),
            Expr::Field(object, _) => self.type_name(object)
                .map_or(false, |n| self.globals.enums.contains_key(n)),
            Expr::Name(name) => {
                self.lookup(name).is_err() && self.globals.consts.contains_key(name.as_str())
            }
            _ => false,
        };
        if !fixed {
            return Err("a 'case' needs a fixed value".into());
        }
        let found = self.type_of(value)?;
        same(subject, &found, "case")
    }

    fn parent(&self) -> Result<&'a Info<'a>, String> {
        let name = self.class.and_then(|c| c.def.parent.as_ref())
            .ok_or("'super' needs a parent class")?;
        Ok(&self.globals.classes[name.as_str()])
    }

    // A child's constructor builds the parent part first, before touching "self"
    fn super_call(&mut self, body: &[Stmt]) -> Checked {
        let missing = || "this constructor must start with super(...)".to_string();
        let first = body.first().ok_or_else(missing)?;
        let StmtKind::Expr(Expr::Call(callee, args)) = &first.kind else {
            return Err(missing());
        };
        if **callee != Expr::Super {
            return Err(missing());
        }
        self.line = first.line;
        let parent = self.parent()?;
        // "self" is not ready while the arguments are computed
        let class = self.class.take();
        let result = match parent.constructor() {
            Some(m) if !m.public => Err("the parent constructor is private".into()),
            Some(m) => self.arguments(&m.function, args),
            None if args.is_empty() => Ok(()),
            None => Err("the parent constructor takes no arguments".into()),
        };
        self.class = class;
        result
    }

    // Checks the arguments of a function, method or constructor
    fn arguments(&self, f: &Function, args: &[Arg]) -> Checked {
        for (param, given) in f.params.iter().zip(order_args(f, args)?) {
            match given {
                Some(value) => {
                    let what = format!("argument '{}' of '{}'", param.name, f.name);
                    self.check_value(&self.resolve(&param.ty)?, value, &what)?;
                }
                None if param.default.is_some() => {}
                None => {
                    return Err(format!("missing argument '{}' for '{}'", param.name, f.name));
                }
            }
        }
        Ok(())
    }

    // A name may hide one of an outer block, not one of the same block
    fn declare(&mut self, name: &str, ty: Ty) -> Checked {
        if name == "Console" {
            return Err(format!("'{name}' is a built-in name"));
        }
        if self.variables[self.scope_start..].iter().any(|v| v.name == name) {
            return Err(format!("'{name}' is already declared in this block"));
        }
        if ty == Ty::Void {
            return Err(format!("'{name}' cannot be Void"));
        }
        let narrowed = RefCell::default();
        self.variables.push(Variable { name: name.to_string(), ty, narrowed, constant: false });
        Ok(())
    }

    // For the lowering to NIR: where "is" has shown a variable to be of a
    // narrower type than it was declared with
    fn note_narrowed(&self, node: &Expr, name: &str, now: &Ty) {
        let plain = |t: &Ty| match t {
            Ty::Optional(inner) => (**inner).clone(),
            other => other.clone(),
        };
        let declared = self.position(name).map(|i| plain(&self.variables[i].ty));
        if declared.map_or(false, |d| d != plain(now)) {
            self.mark(node, &format!("narrowed:{}", plain(now)));
        }
    }

    // The type a name has here, after narrowing
    fn lookup(&self, name: &str) -> Result<Ty, String> {
        let index = self.position(name).ok_or_else(|| {
            if self.globals.templates.contains_key(name) {
                return format!("'{name}' takes its types from each call: call it, or write its types to use it as a value");
            }
            format!("'{name}' is not declared")
        })?;
        if index < self.captured {
            let mut used = self.used.borrow_mut();
            if !used.iter().any(|u| u == name) {
                used.push(name.to_string());
            }
        }
        let v = &self.variables[index];
        Ok(v.narrowed.borrow().clone().unwrap_or_else(|| v.ty.clone()))
    }

    fn position(&self, name: &str) -> Option<usize> {
        self.variables.iter().rposition(|v| v.name == name)
    }

    // Records what the condition proves, and remembers the old state to undo
    // Remembers what "condition" being "truth" tells us about the variables
    fn narrow(&self, condition: &Expr, truth: bool) {
        let mut facts = Vec::new();
        learned_when(condition, truth, &mut facts);
        for (name, ty) in facts {
            let Some(index) = self.position(name) else {
                continue;
            };
            let v = &self.variables[index];
            let current = v.narrowed.borrow().clone().unwrap_or_else(|| v.ty.clone());
            let next = match ty {
                None => match &current {
                    Ty::Optional(inner) => (**inner).clone(),
                    _ => continue,
                },
                // Only towards a more exact type, so nothing is lost
                Some(t) => match self.resolve(t) {
                    Ok(t) if self.narrows(&current, &t) => t,
                    _ => continue,
                },
            };
            let before = v.narrowed.replace(Some(next));
            self.checks.borrow_mut().push((index, before));
        }
    }

    fn narrows(&self, from: &Ty, to: &Ty) -> bool {
        let plain = match from {
            Ty::Optional(inner) => &**inner,
            other => other,
        };
        *plain == Ty::Any || self.fits(plain, to, "").is_ok()
    }

    // Leaving the block: go back to what was known at "mark"
    // Forgets everything learned since "mark"
    fn widen(&self, mark: usize) {
        let learned: Vec<_> = self.checks.borrow_mut().drain(mark..).collect();
        for (index, before) in learned.into_iter().rev() {
            if let Some(v) = self.variables.get(index) {
                v.narrowed.replace(before);
            }
        }
    }

    // An assignment cancels what was known about the variable
    // A new value: what was known about the variable is gone for good
    fn forget(&self, index: usize) {
        self.variables[index].narrowed.replace(None);
        for (i, before) in self.checks.borrow_mut().iter_mut() {
            if *i == index {
                *before = None;
            }
        }
    }

    // One body: parameters become variables, contracts are checked as Bool,
    // and every path must return if there is a return type
    fn function(&mut self, f: &Function, constructor: bool) -> Checked {
        self.line = f.line;
        self.constructing = constructor;
        let returns = if constructor {
            if f.returns.name != "Self" || f.returns.nullable {
                return Err("a constructor is declared 'as Self'".into());
            }
            Ty::Void
        } else if f.returns.name.is_empty() {
            let known = self.globals.inferred.borrow().get(&f.name).cloned();
            match known {
                Some(known) => known,
                None => {
                    self.globals.inferring.borrow_mut().push((f.name.clone(), None));
                    Ty::Param(UNKNOWN.into())
                }
            }
        } else {
            self.resolve(&f.returns)?
        };
        // Defaults are checked first: they cannot see "self" or the parameters
        let class = self.class.take();
        for p in &f.params {
            if let Some(default) = &p.default {
                self.check_value(&self.resolve(&p.ty)?, default, "default value")?;
            }
        }
        self.class = class;
        for p in &f.params {
            let ty = self.resolve(&p.ty)?;
            self.declare(&p.name, ty)?;
        }
        self.returns = Some(returns.clone());

        for c in f.contracts.iter().filter(|c| c.requires) {
            self.line = c.line;
            let found = self.type_of(&c.condition)?;
            same(&Ty::Bool, &found, "requires")?;
        }
        // A subclass may override methods, and its fields are not ready yet
        self.restricted = constructor && self.class.map_or(false, |c| c.def.open);
        let mut skip = 0;
        // A case of an enum has nothing to give its enum
        if constructor && self.class.map_or(false, |c| c.def.parent.as_ref()
            .map_or(false, |p| self.globals.classes[p.as_str()].def.cases.is_empty()))
        {
            self.super_call(&f.body)?;
            skip = 1;
        }
        self.allowed = errors_of(f);
        if skip == 1 {
            let parent = self.class.and_then(|c| c.def.parent.as_deref());
            if let Some(m) = parent.and_then(|p| self.globals.classes[p].constructor()) {
                self.may_throw(&errors_of(&m.function), "super(...)")?;
            }
        }
        self.block(&f.body[skip..])?;
        self.allowed.clear();
        let returns = if returns == Ty::Param(UNKNOWN.into()) {
            let found = self.globals.inferring.borrow_mut().pop().and_then(|(_, t)| t);
            let found = found.unwrap_or(Ty::Void);
            self.globals.inferred.borrow_mut().insert(f.name.clone(), found.clone());
            found
        } else {
            returns
        };
        if returns != Ty::Void && !self.no_body && !always_returns(&f.body) {
            self.line = f.line;
            return Err(format!("not every path in '{}' returns a value", f.name));
        }
        self.in_ensures = true;
        self.result = Some(returns).filter(|t| *t != Ty::Void);
        for c in f.contracts.iter().filter(|c| !c.requires) {
            self.line = c.line;
            let found = self.type_of(&c.condition)?;
            same(&Ty::Bool, &found, "ensures")?;
        }
        Ok(())
    }

    // A block is a scope: its variables are dropped at the end
    fn block(&mut self, body: &[Stmt]) -> Checked {
        let outer = self.scope_start;
        self.scope_start = self.variables.len();
        let mark = self.checks.borrow().len();
        for (number, s) in body.iter().enumerate() {
            match &s.kind {
                StmtKind::Defer(deferred) => self.deferred(deferred, &body[number + 1..])?,
                _ => self.statement(s)?,
            }
        }
        self.widen(mark);
        self.variables.truncate(self.scope_start);
        self.scope_start = outer;
        Ok(())
    }

    // The statement form: each case is a block
    fn match_statement(
        &mut self,
        subject: &Expr,
        arms: &[(Arm, Vec<Stmt>)],
        otherwise: Option<&[Stmt]>,
    ) -> Checked {
        let written: Vec<&Arm> = arms.iter().map(|(arm, _)| arm).collect();
        let bound = self.match_patterns(subject, &written, otherwise.is_some())?;
        for ((arm, body), names) in arms.iter().zip(bound) {
            let (outer, mark) = (self.scope_start, self.variables.len());
            self.scope_start = mark;
            for (name, ty) in names {
                self.declare(&name, ty)?;
            }
            if let Some(guard) = &arm.guard {
                let found = self.type_of(guard)?;
                same(&Ty::Bool, &found, "when")?;
            }
            self.block(body)?;
            self.variables.truncate(mark);
            self.scope_start = outer;
        }
        if let Some(body) = otherwise {
            self.block(body)?;
        }
        // One of them ran, and none is known to have
        for (_, body) in arms {
            self.forget_assigned(body);
        }
        if let Some(body) = otherwise {
            self.forget_assigned(body);
        }
        Ok(())
    }

    // Checked here against what is known at the END of the block, where it will run
    // It runs after "rest", or in the middle of it: what "rest" assigns is
    // not known, and nothing may be thrown out of it
    fn deferred(&mut self, deferred: &Stmt, rest: &[Stmt]) -> Checked {
        self.line = deferred.line;
        self.forget_assigned(rest);
        let allowed = std::mem::take(&mut self.allowed);
        let mark = self.checks.borrow().len();
        let checked = self.statement(deferred);
        self.widen(mark);
        self.allowed = allowed;
        checked.map_err(|message| format!("in 'defer': {message}"))
    }

    // A loop runs again, so what it assigns is not known even at its start
    fn forget_assigned(&self, body: &[Stmt]) {
        let mut names = Vec::new();
        assigned(body, &mut names);
        for index in names.iter().filter_map(|name| self.position(name)) {
            self.forget(index);
        }
    }

    fn condition(&mut self, e: &Expr) -> Checked {
        let found = self.type_of(e)?;
        same(&Ty::Bool, &found, "condition")
    }

    // One case for each kind of statement
    fn statement(&mut self, s: &Stmt) -> Checked {
        self.line = s.line;
        match &s.kind {
            // "var": the declared type wins; without one the value's type is taken
            StmtKind::Var { name, ty, value } => {
                let ty = match (ty, value) {
                    (Some(t), value) => {
                        let declared = self.resolve(t)?;
                        if let Some(v) = value {
                            self.check_value(&declared, v, name)?;
                        }
                        declared
                    }
                    (None, Some(v)) => self.declared_type_of(v)?,
                    (None, None) => return Err(format!("'{name}' needs a type or a value")),
                };
                if ty == Ty::Null {
                    return Err(format!("write the type: var {name} as String? = null;"));
                }
                self.declare(name, ty)?;
            }
            StmtKind::Unpack { names, value } => {
                let types = match self.type_of(value)? {
                    Ty::Tuple(types) => types,
                    other => return Err(format!("only a Tuple can be unpacked, not {other}")),
                };
                if types.len() != names.len() {
                    return Err(format!("the Tuple has {} values, not {}", types.len(), names.len()));
                }
                for (name, ty) in names.iter().zip(types) {
                    self.declare(name, ty)?;
                }
            }
            StmtKind::Const { name, ty, value } => {
                let ty = match ty {
                    Some(t) => {
                        let declared = self.resolve(t)?;
                        self.check_value(&declared, value, name)?;
                        declared
                    }
                    None => self.type_of(value)?,
                };
                if ty == Ty::Null {
                    return Err(format!("write the type: const {name} as String? = null;"));
                }
                self.declare(name, ty)?;
                if let Some(made) = self.variables.last_mut() {
                    made.constant = true;
                }
            }
            // Assignment has the most rules: constants, properties, structs, ownership
            // (self only), collections, narrow types and narrowing, checked in that order
            StmtKind::Assign { target, op, value } => {
                if self.is_constant_target(target) {
                    return Err("a constant cannot be changed".into());
                }
                // A property: its "set" is called, and its "get" first for "+="
                if self.property(target, true)?.is_some() {
                    if self.restricted {
                        return Err("an 'open' constructor cannot call methods".into());
                    }
                    let held = self.property(target, true)?.ok_or("no property")?;
                    if *op == AssignOp::Set {
                        return self.check_value(&held, value, "assignment");
                    }
                    self.property(target, false)?;
                    // Read by "get", written by "set": one mark serves both
                    let number = |t: &Ty| matches!(t, Ty::Int | Ty::Float | Ty::ULong | Ty::Decimal);
                    let joins = *op == AssignOp::Add && held == Ty::Str;
                    if !number(&held) && !joins {
                        return Err(format!("this operator does not work on {held}"));
                    }
                    return self.check_value(&held, value, "assignment");
                }
                // "p.x = 1" gives the variable "p" a copy with another "x"
                let copied = self.struct_field(target)?;
                let named = match target {
                    Expr::Name(name) => Some(name),
                    Expr::Field(object, _) if copied => match &**object {
                        Expr::Name(name) => Some(name),
                        _ => None,
                    },
                    _ => None,
                };
                if let Some(name) = named {
                    if self.position(name).map_or(false, |i| self.variables[i].constant) {
                        return Err("a constant cannot be changed".into());
                    }
                    if self.position(name).map_or(false, |i| i < self.captured) {
                        return Err(format!(
                            "a function value has a copy of '{name}' and cannot change it"
                        ));
                    }
                }
                match target {
                    Expr::Field(object, _) if !copied => {
                        self.check_owner(object)?;
                        self.check_record(object)?;
                    }
                    Expr::Index(array, _) => self.check_mutable(array)?,
                    _ => {}
                }
                let local = match target {
                    Expr::Name(name) => self.position(name),
                    _ => None,
                };
                if let Expr::Index(whole, key) = target {
                    if self.type_of(whole)? == Ty::Str {
                        return Err("a String cannot be changed".into());
                    }
                    if let Ty::Map(wanted, held) = self.type_of(whole)? {
                        if *op != AssignOp::Set {
                            return Err("a key may be missing: write m[k] = (m[k] ?? 0) + 1;".into());
                        }
                        self.check_value(&wanted, key, "key")?;
                        return self.check_value(&held, value, "assignment");
                    }
                    if matches!(self.type_of(whole)?, Ty::Tuple(_)) {
                        return Err("a Tuple cannot be changed".into());
                    }
                }
                let place = target;
                let target = self.declared_type_of(target)?;
                // "x = null" is checked against the declared type, not the narrowed one
                let expected = match (local, op) {
                    (Some(i), AssignOp::Set) => self.variables[i].ty.clone(),
                    _ => target.clone(),
                };
                // "total += 1": an Int is exact as a Decimal
                // "b += 5" checks the result, not the 5
                let sized = match (&expected, op) {
                    (_, AssignOp::Set) => None,
                    (Ty::Sized(limit), _) => Some(*limit),
                    (Ty::ULong, _) => Some(Limit::UInt64),
                    _ => None,
                };
                if let Some(limit) = sized {
                    let found = self.type_of(value)?;
                    if found != base(limit) && !(limit == Limit::UInt64 && found == Ty::Int) {
                        return Err(format!("assignment: expected {}, found {found}", base(limit)));
                    }
                    self.globals.narrows.borrow_mut().insert(place as *const Expr, limit);
                }
                let counted = expected == Ty::Decimal
                    && matches!(op, AssignOp::Add | AssignOp::Sub | AssignOp::Mul
                        | AssignOp::Div | AssignOp::Rem)
                    && self.type_of(value)? == Ty::Int;
                if !counted && sized.is_none() {
                    self.check_value(&expected, value, "assignment")?;
                }
                if let Some(i) = local {
                    let narrowed = self.variables[i].narrowed.borrow().clone();
                    if let (Some(n), AssignOp::Set) = (narrowed, op) {
                        if self.check_value(&n, value, "").is_err() {
                            self.forget(i);
                        }
                    }
                }
                let target = decay(target);
                let allowed = match op {
                    AssignOp::Set => true,
                    AssignOp::Add => matches!(target, Ty::Int | Ty::ULong | Ty::Float | Ty::Decimal | Ty::Str),
                    AssignOp::Sub | AssignOp::Mul | AssignOp::Div | AssignOp::Rem => {
                        matches!(target, Ty::Int | Ty::ULong | Ty::Float | Ty::Decimal)
                    }
                    AssignOp::BitOr | AssignOp::BitXor | AssignOp::BitAnd | AssignOp::Shl
                    | AssignOp::Shr => matches!(target, Ty::Int | Ty::ULong),
                    AssignOp::Pow => matches!(target, Ty::Int | Ty::ULong | Ty::Float),
                };
                if !allowed {
                    return Err(format!("this operator does not work on {target}"));
                }
            }
            // Each branch knows its condition is true, and that the earlier ones were
            // false. widen() undoes that knowledge afterwards
            StmtKind::If { branches, otherwise } => {
                let mark = self.checks.borrow().len();
                for (condition, body) in branches {
                    self.condition(condition)?;
                    let inside = self.checks.borrow().len();
                    self.narrow(condition, true);
                    self.block(body)?;
                    self.widen(inside);
                    // The next branches run only when this condition is false
                    self.narrow(condition, false);
                }
                self.block(otherwise)?;
                self.widen(mark);
                // "if x == null then return; end": x is not null afterwards
                if otherwise.is_empty() && branches.iter().all(|(_, b)| always_leaves(b)) {
                    for (condition, _) in branches {
                        self.narrow(condition, false);
                    }
                }
            }
            // What the body assigns is forgotten first: on the second round the value may
            // already have changed
            StmtKind::While { condition, body } => {
                self.forget_assigned(body);
                self.condition(condition)?;
                let mark = self.checks.borrow().len();
                self.narrow(condition, true);
                self.block(body)?;
                self.widen(mark);
            }
            StmtKind::For { name, from, to, step, body, .. } => {
                let element = self.range_type(from, to, step.as_ref())?;
                self.forget_assigned(body);
                let outer = self.scope_start;
                let mark = self.variables.len();
                self.scope_start = mark;
                self.declare(name, element)?;
                self.block(body)?;
                self.variables.truncate(mark);
                self.scope_start = outer;
            }
            StmtKind::ForEach { name, items, body } => {
                // The array is read once, before the first round
                let element = match self.type_of(items)? {
                    // Written out as a loop of "receive", by templates.rs
                    Ty::Object(class) if class.starts_with("Channel of ") => {
                        self.requests_channel_loop(items);
                        return Err("the loop over a channel is not written out yet".into());
                    }
                    Ty::Array(element) => *element,
                    Ty::List => any_or_null(),
                    Ty::Str => Ty::Char,
                    other @ Ty::Optional(_) => {
                        return Err(format!("cannot loop over {other}; {NULL_HINT}"));
                    }
                    other => return Err(format!("cannot loop over {other}")),
                };
                self.forget_assigned(body);
                let outer = self.scope_start;
                let mark = self.variables.len();
                self.scope_start = mark;
                self.declare(name, element)?;
                self.block(body)?;
                self.variables.truncate(mark);
                self.scope_start = outer;
            }
            StmtKind::Assert(value) => {
                let found = self.type_of(value)?;
                same(&Ty::Bool, &found, "assert")?;
            }
            StmtKind::Throw(value) => {
                let found = self.type_of(value)?;
                self.is_error(&found)?;
                let Ty::Object(class) = found else {
                    return Err("only an Error can be thrown".into());
                };
                self.may_throw(&[class], "'throw'")?;
            }
            // The classes caught are added to "allowed" while the body is checked, and
            // taken off again for the catch blocks
            StmtKind::Try { body, catches } => {
                let mut types: Vec<Ty> = Vec::new();
                for c in catches {
                    self.line = c.line;
                    let ty = self.resolve(&c.ty)?;
                    self.is_error(&ty)?;
                    if types.iter().any(|earlier| self.fits(earlier, &ty, "").is_ok()) {
                        return Err(format!("an earlier 'catch' already takes every {ty}"));
                    }
                    types.push(ty);
                }
                let outer = self.allowed.len();
                self.allowed.extend(types.iter().filter_map(|t| match t {
                    Ty::Object(class) => Some(class.clone()),
                    _ => None,
                }));
                let checked = self.block(body);
                self.allowed.truncate(outer);
                checked?;
                // The body may have stopped half-way
                self.forget_assigned(body);
                for (c, ty) in catches.iter().zip(types) {
                    let outer = self.scope_start;
                    let mark = self.variables.len();
                    self.scope_start = mark;
                    self.declare(&c.name, ty)?;
                    self.block(&c.body)?;
                    self.variables.truncate(mark);
                    self.scope_start = outer;
                }
            }
            StmtKind::Return(value) => {
                let mut expected = self.returns.clone().ok_or("'return' outside a function")?;
                // The first "return" says what a function with no "as" returns
                if expected == Ty::Param(UNKNOWN.into()) {
                    let known = self.globals.inferring.borrow().last().and_then(|(_, t)| t.clone());
                    expected = match (known, value) {
                        (Some(known), _) => known,
                        (None, found) => {
                            let found = match found {
                                Some(v) => self.type_of(v)?,
                                None => Ty::Void,
                            };
                            if found == Ty::Null {
                                return Err("write what the function returns: as T?".into());
                            }
                            if let Some(entry) = self.globals.inferring.borrow_mut().last_mut() {
                                entry.1 = Some(found.clone());
                            }
                            found
                        }
                    };
                }
                match value {
                    Some(_) if expected == Ty::Void => {
                        return Err("a Void function cannot return a value".into());
                    }
                    Some(v) => self.check_value(&expected, v, "return")?,
                    None => same(&expected, &Ty::Void, "return")?,
                }
            }
            StmtKind::MacroCall { .. } => return Err("internal error: macro not expanded".into()),
            StmtKind::Block(body) => self.block(body)?,
            StmtKind::Match { subject, arms, otherwise } => {
                self.match_statement(subject, arms, otherwise.as_deref())?;
            }
            StmtKind::Defer(deferred) => self.deferred(deferred, &[])?,
            StmtKind::Expr(e) => {
                self.type_of(e)?;
            }
            StmtKind::Break | StmtKind::Continue => {}
            StmtKind::GroupAssign { fields, values } => {
                let class = self.class.ok_or("group assignment is only for methods")?;
                self.check_record(&Expr::SelfRef)?;
                for (name, value) in fields.iter().zip(values) {
                    let (_, field, owner) = class.field(name)
                        .ok_or_else(|| format!("no field '{name}' in '{}'", class.def.name))?;
                    self.private_check(owner, field.public, name)?;
                    self.check_value(&self.resolve(&field.ty)?, value, name)?;
                }
            }
        }
        Ok(())
    }

    // The type of any expression: the centre of the checker
    // What reading the value gives: a Byte is read as an Int
    fn type_of(&self, e: &Expr) -> Result<Ty, String> {
        self.declared_type_of(e).map(decay)
    }

    // The same, before narrowing is applied to it
    // The same, but a sized variable, field or element keeps its own type
    fn declared_type_of(&self, e: &Expr) -> Result<Ty, String> {
        if matches!(e, Expr::Call(..) | Expr::Field(..)) {
            if let Some((base, case)) = self.case_of(e, None)? {
                return self.make_case(e, base, case);
            }
        }
        Ok(match e {
            Expr::Int(_) => Ty::Int,
            Expr::Float(_) => Ty::Float,
            Expr::Decimal(_) if self.globals.decimal => Ty::Decimal,
            Expr::Decimal(_) => {
                return Err("'1.5d' is the built-in Decimal, but this program has its own".into());
            }
            Expr::Bool(_) => Ty::Bool,
            Expr::Char(_) => Ty::Char,
            Expr::Str(_) => Ty::Str,
            Expr::Null => Ty::Null,
            Expr::Interpolation(parts) => {
                for part in parts {
                    match self.type_of(part)? {
                        Ty::Optional(inner) if *inner == Ty::Any => {}
                        found @ Ty::Optional(_) => {
                            return Err(format!("{found} cannot be used in a string; {NULL_HINT}"));
                        }
                        found if found == Ty::Null
                        || !self.printable(&found) => {
                            return Err("this value cannot be used in a string".into());
                        }
                        _ => {}
                    }
                }
                Ty::Str
            }
            // A function's name used as a value
            Expr::Name(name)
                if self.position(name).is_none()
                    && !self.globals.consts.contains_key(name.as_str())
                    && self.globals.functions.contains_key(name.as_str()) =>
            {
                let f = self.globals.functions[name.as_str()];
                if !f.generics.is_empty() || f.native || f.throws {
                    return Err(format!("'{name}' cannot be used as a value"));
                }
                self.mark(e, "fn");
                let params =
                    f.params.iter().map(|p| self.resolve(&p.ty)).collect::<Result<_, _>>()?;
                Ty::Function(params, Box::new(self.resolve(&f.returns)?))
            }
            // Nothing expected here, so its parameters must have written types
            Expr::Lambda(lambda) => self.lambda_type(e, lambda, None)?,
            // Which task it makes depends on what the call gives: templates.rs
            // writes it out once that is known, and everything is checked again
            Expr::Spawn(work) => {
                // "use try" does not help here: the call runs later, outside that try
                let made = self.type_of(work).map_err(|problem| match problem.find(": use try ... catch") {
                    Some(at) => format!(
                        "{}, so 'spawn' cannot start it, also inside try: a task cannot throw to \
                         the code that waits for it. Spawn a function that catches the error itself",
                        &problem[..at]
                    ),
                    None => problem,
                })?;
                let Ty::Function(_, returns) = made else {
                    return Err("'spawn' starts a call".into());
                };
                self.globals.requests.borrow_mut().push(Request {
                    node: e as *const Expr,
                    template: crate::templates::SPAWN.into(),
                    types: vec![("T".into(), written_type(&returns))],
                    line: self.line,
                });
                return Err("the type of this task is not known yet".into());
            }
            Expr::Name(name) => match (self.lookup(name), self.globals.consts.get(name.as_str())) {
                (Ok(ty), _) => {
                    self.note_narrowed(e, name, &ty);
                    ty
                }
                (Err(_), Some(field)) => {
                    self.globals.owners.borrow_mut()
                        .insert(e as *const Expr, "const".into());
                    self.resolve(&field.ty)?
                }
                (Err(_), None) if name == "Math" || name == "File" => {
                    return Err(format!("{name} needs: import Nawa.{name};"));
                }
                (Err(message), None) => return Err(message),
            },
            Expr::Match { subject, arms, otherwise } => {
                self.match_type(subject, arms, otherwise.as_deref())?
            }
            Expr::Array(items) => {
                let (first, rest) = items.split_first()
                    .ok_or("an empty array needs a type: var x as Array of Int = [];")?;
                let element = self.type_of(first)?;
                if element == Ty::Void {
                    return Err("an array cannot hold Void".into());
                }
                if element == Ty::Null {
                    return Err("write the type: var x as Array of String? = [null];".into());
                }
                for item in rest {
                    self.check_value(&element, item, "array element")?;
                }
                Ty::Array(Box::new(element))
            }
            Expr::Index(array, index) => {
                let whole = self.type_of(array)?;
                if let Ty::Map(key, value) = &whole {
                    self.check_value(key, index, "key")?;
                    // The key may be missing
                    return Ok(match &**value {
                        done @ Ty::Optional(_) => done.clone(),
                        other => Ty::Optional(Box::new(other.clone())),
                    });
                }
                let found = self.type_of(index)?;
                same(&Ty::Int, &found, "index")?;
                match whole {
                    Ty::Array(element) => *element,
                    Ty::List => any_or_null(),
                    Ty::Str => Ty::Char,
                    Ty::Tuple(types) => match &**index {
                        // The position decides the type, so it must be written out
                        Expr::Int(i) => usize::try_from(*i).ok()
                            .and_then(|i| types.get(i).cloned())
                            .ok_or(format!("this Tuple has no place {i}"))?,
                        _ => return Err("a Tuple's index must be a number like 0".into()),
                    },
                    other @ Ty::Optional(_) => {
                        return Err(format!("{other} cannot be indexed; {NULL_HINT}"));
                    }
                    other => return Err(format!("{other} cannot be indexed")),
                }
            }
            Expr::Range(from, to, step, _) => {
                Ty::Array(Box::new(self.range_type(from, to, step.as_deref())?))
            }
            Expr::Slice(whole, from, to, _) => {
                let ty = self.type_of(whole)?;
                for end in [from, to] {
                    let found = self.type_of(end)?;
                    same(&Ty::Int, &found, "slice")?;
                }
                match ty {
                    Ty::Array(_) | Ty::List | Ty::Str => ty,
                    other => return Err(format!("{other} cannot be sliced")),
                }
            }
            Expr::ResultValue => self.result.clone()
                .ok_or("'result' is only for 'ensures' of a non-Void function")?,
            Expr::Try(_) => {
                return Err("write the type of what 'try' gives: var r as Result of ... = try ...;".into());
            }
            Expr::Old(inner) => {
                if !self.in_ensures {
                    return Err("'old' is only allowed in 'ensures'".into());
                }
                // "old" runs at entry, so later checks say nothing about it
                let known: Vec<Option<Ty>> =
                    self.variables.iter().map(|v| v.narrowed.replace(None)).collect();
                let found = self.type_of(inner);
                for (v, ty) in self.variables.iter().zip(known) {
                    v.narrowed.replace(ty);
                }
                found?
            }
            Expr::Unary(op, inner) => {
                let ty = self.type_of(inner)?;
                match (op, ty) {
                    (UnaryOp::Not, Ty::Bool) => Ty::Bool,
                    (UnaryOp::Neg, t @ (Ty::Int | Ty::Float | Ty::Decimal)) => t,
                    (UnaryOp::BitNot, t @ (Ty::Int | Ty::ULong)) => t,
                    (UnaryOp::Plus, t @ (Ty::Int | Ty::ULong | Ty::Float | Ty::Decimal)) => t,
                    (_, t) => return Err(format!("this operator does not work on {t}")),
                }
            }
            Expr::Safe(object, body) => {
                let found = self.type_of(object)?;
                let Ty::Optional(value) = found else {
                    return Err(format!("'?.' needs a value that may be null, found {found}"));
                };
                self.receivers.borrow_mut().push((*value, (**object).clone()));
                let result = self.type_of(body);
                self.receivers.borrow_mut().pop();
                match result? {
                    done @ (Ty::Void | Ty::Optional(_)) => done,
                    other => Ty::Optional(Box::new(other)),
                }
            }
            Expr::Is(value, ty) => {
                let from = self.type_of(value)?;
                let plain = match &from {
                    Ty::Optional(inner) => &**inner,
                    other => other,
                };
                if !matches!(plain, Ty::Any | Ty::Object(_)) {
                    return Err(format!("'is' works on Any and on objects, not on {from}"));
                }
                let target = self.resolve(ty)?;
                if !matches!(target, Ty::Int | Ty::ULong | Ty::Float | Ty::Decimal | Ty::Bool | Ty::Char | Ty::Str
                    | Ty::List | Ty::Object(_))
                {
                    return Err(format!("'is' cannot test for {target}"));
                }
                // The compiler needs to know which type was asked for
                self.mark(e, &format!("is:{target}"));
                Ty::Bool
            }
            Expr::Tuple(items) => {
                let mut types = Vec::new();
                for item in items {
                    let ty = self.type_of(item)?;
                    if matches!(ty, Ty::Void | Ty::Null) {
                        return Err("write the Tuple's type to put null in it".into());
                    }
                    types.push(ty);
                }
                Ty::Tuple(types)
            }
            Expr::Map(pairs) => {
                let Some((first_key, first_value)) = pairs.first() else {
                    return Err("write the type of the empty map: var m as Map of (String, Int) = [:];"
                        .into());
                };
                let (key, value) = (self.type_of(first_key)?, self.type_of(first_value)?);
                if !matches!(key, Ty::Int | Ty::Str | Ty::Char | Ty::Bool | Ty::Enum(_)) {
                    return Err(format!("{key} cannot be a Map key"));
                }
                if matches!(value, Ty::Void | Ty::Null) {
                    return Err("write the Map's type to put null in it".into());
                }
                let map = Ty::Map(Box::new(key), Box::new(value));
                self.check_value(&map, e, "map")?;
                map
            }
            Expr::It => self.receivers.borrow().last().map(|(ty, _)| ty.clone())
                .ok_or("internal error: nothing before '?.'")?,
            Expr::Coalesce(left, right) => {
                let found = self.type_of(left)?;
                let Ty::Optional(value) = found else {
                    return Err(format!("'??' needs a value that may be null, found {found}"));
                };
                if **right == Expr::Null {
                    return Err("'?? null' does nothing".into());
                }
                // A literal array takes its element type from the left side
                if matches!(**right, Expr::Array(_)) {
                    self.check_value(&value, right, "'??'")?;
                    return Ok(*value);
                }
                match self.type_of(right)? {
                    other @ Ty::Optional(_) => {
                        let result = Ty::Optional(value);
                        self.fits(&result, &other, "'??'")?;
                        // The lowering must keep the null the right side may give
                        self.mark(e, "nullable");
                        result
                    }
                    other => {
                        self.fits(&value, &other, "'??'")?;
                        *value
                    }
                }
            }
            // Comparisons and "and"/"or" first (the right side of those is narrowed by the
            // left), then arithmetic, where both sides need one type
            Expr::Binary(left, op, right) => {
                use BinaryOp::*;
                let condition: &Expr = left;
                let left = self.type_of(left)?;
                // "x != null and ...", "x == null or ...": the right side knows more
                let mark = self.checks.borrow().len();
                if matches!(op, And | Or) {
                    self.narrow(condition, *op == And);
                }
                let right = self.type_of(right);
                self.widen(mark);
                let right = right?;
                if matches!(op, Eq | NotEq) {
                    // Null can be compared with anything that may hold it, and
                    // "T?" with a T. Comparing a plain T with null is harmless.
                    let plain = |t: &Ty| match t {
                        Ty::Optional(inner) => (**inner).clone(),
                        other => other.clone(),
                    };
                    let (a, b) = (plain(&left), plain(&right));
                    let ok = wider(&a, &b).is_some()
                        || a == Ty::Null && b != Ty::Void
                        || b == Ty::Null && a != Ty::Void
                        || !matches!(a, Ty::Void | Ty::Array(_) | Ty::List | Ty::Tuple(_) | Ty::Map(..) | Ty::Function(..))
                            && !matches!(b, Ty::Array(_) | Ty::List | Ty::Tuple(_) | Ty::Map(..) | Ty::Function(..))
                            && (self.fits(&a, &b, "").is_ok() || self.fits(&b, &a, "").is_ok());
                    if !ok {
                        return Err(format!("cannot compare {left} with {right}"));
                    }
                    return Ok(Ty::Bool);
                }
                if let Some(found @ Ty::Optional(_)) =
                    [&left, &right].into_iter().find(|t| matches!(t, Ty::Optional(_)))
                {
                    return Err(format!("this operator does not work on {found}; {NULL_HINT}"));
                }
                // An Int joins a Decimal in arithmetic: nothing is lost
                let (left, right) = match wider(&left, &right) {
                    Some(both) if !matches!(op, And | Or) => (both.clone(), both),
                    _ => (left, right),
                };
                same(&left, &right, "both sides")?;
                let (allowed, result) = match op {
                    And | Or => (left == Ty::Bool, Ty::Bool),
                    Eq | NotEq => (true, Ty::Bool), // Returned above
                    Less | LessEq | Greater | GreaterEq => {
                        (matches!(left, Ty::Int | Ty::ULong | Ty::Float | Ty::Decimal | Ty::Char | Ty::Str), Ty::Bool)
                    }
                    Add => (matches!(left, Ty::Int | Ty::ULong | Ty::Float | Ty::Decimal | Ty::Str), left.clone()),
                    Sub | Mul | Div | Rem => (matches!(left, Ty::Int | Ty::ULong | Ty::Float | Ty::Decimal), left.clone()),
                    BitOr | BitXor | BitAnd | Shl | Shr => (matches!(left, Ty::Int | Ty::ULong), left.clone()),
                    Pow => (matches!(left, Ty::Int | Ty::ULong | Ty::Float), left.clone()),
                };
                if !allowed {
                    return Err(format!("this operator does not work on {left}"));
                }
                result
            }
            Expr::SelfRef if self.restricted => {
                return Err("in the constructor of an 'open' class, 'self' is only for fields \
                            (no method calls, no passing it on)".into());
            }
            Expr::SelfRef if self.this.is_some() => {
                self.this.clone().ok_or("no 'self' here")?
            }
            Expr::SelfRef => {
                let class = self.class.ok_or("'self' is only for methods")?;
                Ty::Object(class.def.name.clone())
            }
            Expr::Field(object, name) if self.type_name(object).is_some() => {
                let owner = self.type_name(object).ok_or("not a type")?;
                self.type_member(e, owner, name)?
            }
            Expr::Field(..) if self.property(e, false)?.is_some() => {
                self.property(e, false)?.ok_or("no property")?
            }
            Expr::Field(object, name) => {
                // "self.field" is always allowed, even in a restricted constructor
                let class = if **object == Expr::SelfRef && self.this.is_none() {
                    let class = self.class.ok_or("'self' is only for methods")?;
                    self.globals.owners.borrow_mut()
                        .insert(e as *const Expr, class.def.name.clone());
                    class
                } else if matches!(self.type_of(object)?, Ty::Str) {
                    if name != "length" {
                        return Err(format!("a String has no '{name}'"));
                    }
                    self.mark(e, "length");
                    return Ok(Ty::Int);
                } else if matches!(self.type_of(object)?, Ty::Array(_) | Ty::List | Ty::Map(..)) {
                    if name != "length" {
                        return Err(format!("an array has no '{name}'"));
                    }
                    self.mark(e, "length");
                    return Ok(Ty::Int);
                } else {
                    self.member_class(e, object)?
                };
                let (_, field, owner) = class.field(name)
                    .ok_or_else(|| format!("no field '{name}' in '{}'", class.def.name))?;
                self.private_check(owner, field.public, name)?;
                self.resolve(&field.ty)?
            }
            Expr::New { class, args, .. } => {
                let found = self.globals.classes.get(class.as_str())
                    .ok_or_else(|| format!("unknown class '{class}'"))?;
                if found.def.abstract_ && !found.def.open {
                    return Err(format!("'{class}' is a 'static class': none is ever made"));
                }
                if found.def.abstract_ {
                    return Err(format!("'{class}' is abstract: make one of its children"));
                }
                match found.constructor() {
                    Some(m) => {
                        self.private_check(found.def, m.public, class)?;
                        self.arguments(&m.function, args)?;
                        self.may_throw(&errors_of(&m.function), &format!("'new {class}'"))?;
                    }
                    None if args.is_empty() => {}
                    None => return Err(format!("'{class}' takes no arguments")),
                }
                Ty::Object(class.clone())
            }
            // "Char.from(code)": the character, or null if there is none
            Expr::Call(callee, args) if matches!(&**callee, Expr::Field(object, name)
                if name == "from" && **object == Expr::Name("Char".into())
                    && self.lookup("Char").is_err()) =>
            {
                let [arg] = args.as_slice() else {
                    return Err("'Char.from' takes one value".into());
                };
                if arg.name.is_some() {
                    return Err("'Char.from' takes no argument names".into());
                }
                self.check_value(&Ty::Int, &arg.value, "'Char.from'")?;
                self.mark(callee, "charfrom");
                Ty::Optional(Box::new(Ty::Char))
            }
            // "Color.from(value)": the value if the enum has it, or null
            Expr::Call(callee, args) if self.is_enum_from(callee) => {
                let Expr::Field(object, _) = &**callee else {
                    return Err("internal error: not an enum".into());
                };
                let owner = self.type_name(object).ok_or("internal error: not an enum")?;
                let base = self.resolve(&self.globals.enums[owner].base)?;
                let [arg] = args.as_slice() else {
                    return Err(format!("'{owner}.from' takes one value"));
                };
                if arg.name.is_some() {
                    return Err(format!("'{owner}.from' takes no argument names"));
                }
                self.check_value(&base, &arg.value, &format!("'{owner}.from'"))?;
                self.mark(callee, &format!("from:{owner}"));
                Ty::Optional(Box::new(Ty::Enum(owner.to_string())))
            }
            Expr::Call(callee, args) if self.is_value_call(callee) => {
                let (params, returns) = match self.type_of(callee)? {
                    Ty::Function(params, returns) => (params, *returns),
                    found @ Ty::Optional(_) => {
                        return Err(format!("{found} cannot be called; {NULL_HINT}"));
                    }
                    found => return Err(format!("{found} cannot be called")),
                };
                if args.len() != params.len() || args.iter().any(|a| a.name.is_some()) {
                    return Err(format!(
                        "this function takes {} value(s), without names", params.len()
                    ));
                }
                for (param, arg) in params.iter().zip(args) {
                    self.check_value(param, &arg.value, "argument")?;
                }
                self.mark(e, "value");
                returns
            }
            Expr::Call(callee, args) if self.is_added_call(callee) => {
                self.added_call(callee, args)?
            }
            // "Byte(x)": x must fit; text that is not such a number gives null
            Expr::Call(callee, args)
                if matches!(&**callee, Expr::Name(n) if crate::types::limit(n).is_some()) =>
            {
                let Expr::Name(name) = &**callee else {
                    return Err("this cannot be called".into());
                };
                let limit = crate::types::limit(name).ok_or("not a type")?;
                let [arg] = args.as_slice() else {
                    return Err(format!("'{}(...)' takes one value", limit.name()));
                };
                let from = self.type_of(&arg.value)?;
                let target = if limit == Limit::UInt64 { Ty::ULong } else { Ty::Sized(limit) };
                let number = matches!(base(limit), Ty::Int | Ty::ULong | Ty::Float);
                let direct = from == base(limit)
                    || (from == Ty::Int && matches!(limit, Limit::UInt64 | Limit::Float32));
                self.mark(callee, "limit");
                self.globals.narrows.borrow_mut().insert(&**callee as *const Expr, limit);
                if direct {
                    target
                } else if number && from == Ty::Str {
                    Ty::Optional(Box::new(target))
                } else {
                    return Err(format!("cannot convert {from} to {}", limit.name()));
                }
            }
            Expr::Call(callee, args)
                if matches!(&**callee, Expr::Name(n)
                    if is_conversion(n) || (n == "Decimal" && self.globals.decimal
                        && !self.globals.functions.contains_key("Decimal"))) =>
            {
                let Expr::Name(target) = &**callee else {
                    return Err("this cannot be called".into());
                };
                let [arg] = args.as_slice() else {
                    return Err(format!("'{target}(...)' takes one value"));
                };
                if arg.name.is_some() {
                    return Err(format!("'{target}(...)' takes no named arguments"));
                }
                let from = self.type_of(&arg.value)?;
                if let Ty::Optional(_) = from {
                    return Err(format!("cannot convert {from}; {NULL_HINT}"));
                }
                if target == "Decimal" {
                    self.mark(callee, "decimal");
                }
                match (target.as_str(), from) {
                    ("Int", Ty::Int | Ty::ULong | Ty::Float | Ty::Decimal) => Ty::Int,
                    ("Float", Ty::ULong) => Ty::Float,
                    ("Float", Ty::Decimal) => Ty::Float,
                    // Text may not hold a number, so the result can be null
                    ("Int", Ty::Str) => Ty::Optional(Box::new(Ty::Int)),
                    ("Float", Ty::Int | Ty::Float) => Ty::Float,
                    ("Float", Ty::Str) => Ty::Optional(Box::new(Ty::Float)),
                    ("String", Ty::Int | Ty::ULong | Ty::Float | Ty::Decimal | Ty::Bool | Ty::Char | Ty::Str | Ty::Enum(_)) => {
                        Ty::Str
                    }
                    ("Decimal", Ty::Int | Ty::Decimal) => Ty::Decimal,
                    ("Decimal", Ty::Str) => Ty::Optional(Box::new(Ty::Decimal)),
                    ("Decimal", Ty::Float) => {
                        return Err("a Float is not exact; write 1.50d, or Decimal(\"1.50\")".into());
                    }
                    (_, from) => return Err(format!("cannot convert {from} to {target}")),
                }
            }
            // The ordinary calls: constructors through "super", statics, methods and functions
            Expr::Call(callee, args) => {
                let f: &Function = match &**callee {
                    Expr::Name(name) if self.globals.templates.contains_key(name.as_str()) => {
                        return Err(self.ask_copy(callee, name, args)?);
                    }
                    Expr::Name(name) => self.globals.functions.get(name.as_str()).copied()
                        .ok_or_else(|| match name.as_str() {
                            "#spread" => "'..' puts items in '[...]' or for a 'params' parameter".into(),
                            _ => format!("unknown function '{name}'"),
                        })?,
                    Expr::Field(object, name) if self.type_name(object).is_some() => {
                        let owner = self.type_name(object).ok_or("not a type")?;
                        let class = self.globals.classes.get(owner)
                            .ok_or_else(|| format!("'{owner}' has no methods"))?.def;
                        let method = class.static_methods.iter()
                            .find(|m| m.function.name == *name)
                            .ok_or_else(|| format!("'{owner}' has no static '{name}'"))?;
                        self.private_check(class, method.public, name)?;
                        let node: &Expr = callee;
                        self.globals.owners.borrow_mut()
                            .insert(node as *const Expr, format!("static:{owner}"));
                        &method.function
                    }
                    Expr::Super => {
                        return Err("super(...) must be first in a constructor".into());
                    }
                    Expr::Field(object, name) if **object == Expr::Super => {
                        if self.restricted {
                            return Err("an 'open' constructor cannot call methods".into());
                        }
                        let parent = self.parent()?;
                        let (_, slot) = parent.slot(name)
                            .ok_or_else(|| format!("no method '{name}' in the parent"))?;
                        if !slot.method.public {
                            return Err(format!("'{name}' is private in the parent"));
                        }
                        if slot.method.abstract_ {
                            return Err(format!("'{name}' is abstract in the parent: there is no code to run"));
                        }
                        let node: &Expr = callee;
                        self.globals.owners.borrow_mut()
                            .insert(node as *const Expr, parent.def.name.clone());
                        &slot.root.function
                    }
                    Expr::Field(object, name) if self.interface_of(object)?.is_some() => {
                        let interface = self.interface_of(object)?.ok_or("no interface")?;
                        let node: &Expr = callee;
                        self.globals.owners.borrow_mut()
                            .insert(node as *const Expr, interface.name.clone());
                        interface.methods.iter().find(|m| m.name == *name).ok_or_else(|| {
                            format!("no method '{name}' in '{}'", interface.name)
                        })?
                    }
                    Expr::Field(object, name) => {
                        let class = self.member_class(callee, object)?;
                        let (_, slot) = class.slot(name).ok_or_else(|| {
                            format!("no method '{name}' in '{}'", class.def.name)
                        })?;
                        self.private_check(slot.owner, slot.method.public, name)?;
                        &slot.root.function
                    }
                    _ => return Err("this cannot be called".into()),
                };
                self.may_throw(&errors_of(f), &format!("'{}'", f.name))?;
                if !f.generics.is_empty() {
                    return self.generic_call(f, args);
                }
                if f.native {
                    return self.native_call(f, args);
                }
                self.arguments(f, args)?;
                if f.returns.name.is_empty() {
                    return self.returned_by(f);
                }
                // "resolve" reports "Self" as unknown, so it cannot be returned here
                self.resolve(&f.returns)?
            }
            _ => return Err("this expression is not supported yet".into()),
        })
    }
}

// The common type of two, for places that mix them
// The type of an Int beside a Decimal or an UnsignedInteger64
fn wider(a: &Ty, b: &Ty) -> Option<Ty> {
    match (a, b) {
        (t @ (Ty::Decimal | Ty::ULong), Ty::Int) | (Ty::Int, t @ (Ty::Decimal | Ty::ULong)) => {
            Some(t.clone())
        }
        _ => None,
    }
}

// "Int(x)", "Float(x)" and "String(x)"
fn is_conversion(name: &str) -> bool {
    matches!(name, "Int" | "Float" | "String")
}

// A value known without running anything
fn is_constant(e: &Expr) -> bool {
    match e {
        Expr::Int(_) | Expr::Float(_) | Expr::Decimal(_) | Expr::Str(_) | Expr::Char(_) | Expr::Bool(_) => true,
        Expr::Null => true,
        Expr::Unary(UnaryOp::Neg | UnaryOp::Plus, inner) => {
            matches!(**inner, Expr::Int(_) | Expr::Float(_) | Expr::Decimal(_))
        }
        Expr::Array(items) => items.iter().all(is_constant),
        Expr::Field(object, _) => matches!(**object, Expr::Name(_)), // An enum value
        _ => false,
    }
}

// The values of a "enum ... as T": right type, no repeats
// Values are literals of the base type, and no two are the same
fn check_enum(e: &Enum) -> Checked {
    for (index, (name, value)) in e.members.iter().enumerate() {
        let fits = matches!(
            (e.base.name.as_str(), value),
            ("String", Expr::Str(_)) | ("Char", Expr::Char(_)) | ("Int", Expr::Int(_))
        );
        if !fits || e.base.of.is_some() || e.base.nullable {
            return Err(format!("'{name}' is not a {} value", e.base.name));
        }
        if e.members[..index].iter().any(|(n, v)| n == name || v == value) {
            return Err(format!("'{name}' repeats a name or a value in '{}'", e.name));
        }
    }
    Ok(())
}

// "Result of Int.Ok" is shown without the type arguments
// "Result.Ok of Int" is the case "Result.Ok"
fn short_case(class: &str) -> &str {
    class.split(" of ").next().unwrap_or(class)
}
