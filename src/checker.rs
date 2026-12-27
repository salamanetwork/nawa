// Static type checker: runs on the AST before any bytecode is generated.
use crate::ast::*;
use crate::classes::{self, Classes, Info};
use std::{cell::RefCell, collections::HashMap, fmt};

#[derive(Debug, Clone, PartialEq)]
enum Ty {
    Int,
    Float,
    Bool,
    Char,
    Str,
    Void,
    Array(Box<Ty>),
    Object(String),
    Enum(String),
}

impl fmt::Display for Ty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Ty::Str => write!(f, "String"),
            Ty::Object(name) | Ty::Enum(name) => write!(f, "{name}"),
            Ty::Array(inner) => write!(f, "Array of {inner}"),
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

// Simple rule: a "return", or an if/else where every branch returns
fn always_returns(body: &[Stmt]) -> bool {
    body.iter().any(|s| match &s.kind {
        StmtKind::Return(_) => true,
        StmtKind::If { branches, otherwise } => {
            branches.iter().all(|(_, b)| always_returns(b)) && always_returns(otherwise)
        }
        _ => false,
    })
}

type Checked = Result<(), String>;

/// For every "object.member" node: the class of the object.
/// The keys are only compared, never dereferenced.
pub type Owners = HashMap<*const Expr, String>;

struct Globals<'a> {
    functions: HashMap<&'a str, &'a Function>,
    classes: Classes<'a>,
    interfaces: HashMap<&'a str, &'a Interface>,
    enums: HashMap<&'a str, &'a Enum>,
    consts: HashMap<&'a str, &'a Field>,
    math: bool, // "import Nawa.Math;" was written
    owners: RefCell<Owners>,
}

struct Variable {
    name: String,
    ty: Ty,
}

struct Checker<'a> {
    globals: &'a Globals<'a>,
    class: Option<&'a Info<'a>>, // Set inside a method
    variables: Vec<Variable>,
    scope_start: usize,
    returns: Option<Ty>, // Set inside a function
    result: Option<Ty>,  // Set inside "ensures"
    in_ensures: bool,
    static_of: Option<&'a str>, // Set inside a static method
    restricted: bool, // In the constructor of an "open" class
    line: usize,
}

pub fn check(program: &Program) -> Result<Owners, String> {
    let mut globals = Globals {
        functions: HashMap::new(),
        classes: Classes::new(),
        interfaces: HashMap::new(),
        enums: HashMap::new(),
        consts: HashMap::new(),
        math: program.imports.iter().any(|i| i == "Nawa.Math"),
        owners: RefCell::default(),
    };
    for f in &program.functions {
        if globals.functions.insert(f.name.as_str(), f).is_some() {
            return Err(format!("line {}: '{}' is defined twice", f.line, f.name));
        }
    }
    let mut taken = std::collections::HashSet::new();
    for class in &program.classes {
        let builtin = ["Int", "Float", "Bool", "Char", "String", "Void", "Array", "Self", "Console", "Math"];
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
    globals.classes = classes::build(program)?;
    for field in &program.consts {
        let mut c = Checker::new(&globals, None);
        c.constant(field).map_err(|m| format!("constant '{}': {m}", field.name))?;
        if globals.consts.insert(field.name.as_str(), field).is_some() {
            return Err(format!("constant '{}' is defined twice", field.name));
        }
    }

    for f in &program.functions {
        let mut c = Checker::new(&globals, None);
        c.function(f, false).map_err(|m| format!("line {}: {m}", c.line))?;
    }
    for class in &program.classes {
        for field in &class.fields {
            // A field default sees neither "self" nor variables
            let mut c = Checker::new(&globals, None);
            c.line = class.line;
            c.field_default(field).map_err(|m| format!("line {}: {m}", c.line))?;
        }
        let info = &globals.classes[class.name.as_str()];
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
            let mut c = Checker::new(&globals, None);
            c.static_of = Some(&class.name);
            c.function(&method.function, false)
                .map_err(|m| format!("line {}: {m}", c.line))?;
        }
        for method in &class.methods {
            let mut c = Checker::new(&globals, Some(info));
            let constructor = method.function.name == class.name;
            c.function(&method.function, constructor)
                .map_err(|m| format!("line {}: {m}", c.line))?;
        }
    }
    let mut script = Checker::new(&globals, None);
    for s in &program.statements {
        script.statement(s).map_err(|m| format!("line {}: {m}", script.line))?;
    }
    if let Some(main) = globals.functions.get("main") {
        let args_ok = match main.params.as_slice() {
            [] => true,
            [p] => p.ty.name == "Array" && p.ty.of.as_ref().map_or(false, |t| t.name == "String"),
            _ => false,
        };
        if !args_ok || main.returns.name != "Void" {
            return Err(format!(
                "line {}: main must be 'main(args as Array of String) as Void'",
                main.line
            ));
        }
    }
    Ok(globals.owners.into_inner())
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
            scope_start: 0,
            returns: None,
            result: None,
            in_ensures: false,
            restricted: false,
            static_of: None,
            line: 1,
        }
    }

    fn resolve(&self, t: &Type) -> Result<Ty, String> {
        match (t.name.as_str(), &t.of) {
            ("Int", None) => Ok(Ty::Int),
            ("Float", None) => Ok(Ty::Float),
            ("Bool", None) => Ok(Ty::Bool),
            ("Char", None) => Ok(Ty::Char),
            ("String", None) => Ok(Ty::Str),
            ("Void", None) => Ok(Ty::Void),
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
            _ => Err(format!("unknown type '{}'", t.name)),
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

    // The type of "object.name"; also records the object's class
    fn member_class(&self, node: &Expr, object: &Expr) -> Result<&'a Info<'a>, String> {
        let ty = self.type_of(object)?;
        let Ty::Object(name) = &ty else {
            return Err(format!("{ty} has no members"));
        };
        self.globals.owners.borrow_mut().insert(node as *const Expr, name.clone());
        self.globals.classes.get(name.as_str())
            .ok_or_else(|| format!("unknown class '{name}'"))
    }

    fn private_check(&self, owner: &Class, public: bool, member: &str) -> Checked {
        if public || self.current_class() == Some(owner.name.as_str()) {
            Ok(())
        } else {
            Err(format!("'{member}' is private in '{}'", owner.name))
        }
    }

    // A child object can go wherever its parent is expected
    fn fits(&self, expected: &Ty, found: &Ty, what: &str) -> Checked {
        if let (Ty::Object(parent), Ty::Object(child)) = (expected, found) {
            let mut current = Some(child.as_str());
            while let Some(name) = current {
                let info = self.globals.classes.get(name);
                if name == parent
                    || info.map_or(false, |i| i.interfaces.iter().any(|x| *x == parent.as_str()))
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

    // Like "fits", but a literal takes its element type from what is expected
    fn check_value(&self, expected: &Ty, e: &Expr, what: &str) -> Checked {
        if let (Ty::Array(element), Expr::Array(items)) = (expected, e) {
            for item in items {
                self.check_value(element, item, what)?;
            }
            return Ok(());
        }
        let found = self.type_of(e)?;
        self.fits(expected, &found, what)
    }

    // The contents of another object's array cannot be changed either
    fn check_mutable(&self, array: &Expr) -> Checked {
        match array {
            Expr::Field(object, _) => self.check_owner(object),
            Expr::Index(inner, _) => self.check_mutable(inner),
            _ => Ok(()),
        }
    }

    // Tells the compiler that this "object.member" works on an array
    fn mark_array(&self, node: &Expr) {
        self.globals.owners.borrow_mut().insert(node as *const Expr, "Array".into());
    }

    fn is_array_call(&self, callee: &Expr) -> bool {
        match callee {
            Expr::Field(object, _) => {
                **object != Expr::SelfRef && matches!(self.type_of(object), Ok(Ty::Array(_)))
            }
            _ => false,
        }
    }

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

    // A field changes only through "self", a static only inside its class
    fn check_owner(&self, object: &Expr) -> Checked {
        let own_static = self.type_name(object).map_or(false, |n| self.current_class() == Some(n));
        if *object == Expr::SelfRef || own_static {
            Ok(())
        } else {
            Err("only the owner can change this (use 'self', or be inside the class)".into())
        }
    }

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

    fn match_type(
        &self,
        subject: &Expr,
        arms: &[(Pattern, Expr)],
        otherwise: Option<&Expr>,
    ) -> Result<Ty, String> {
        let subject = self.type_of(subject)?;
        if !matches!(subject, Ty::Int | Ty::Str | Ty::Char | Ty::Bool | Ty::Enum(_)) {
            return Err(format!("'match' does not work on {subject}"));
        }
        let mut seen: Vec<&Expr> = Vec::new();
        for (pattern, _) in arms {
            match pattern {
                Pattern::Value(value) => {
                    self.check_pattern(&subject, value)?;
                    if seen.contains(&value) {
                        return Err("this case is written twice".into());
                    }
                    seen.push(value);
                }
                Pattern::Range(from, to) => {
                    if subject != Ty::Int {
                        return Err("a range case needs an Int".into());
                    }
                    self.check_pattern(&subject, from)?;
                    self.check_pattern(&subject, to)?;
                }
            }
        }

        // Without "else", every possible value must have a case
        if otherwise.is_none() {
            let has = |wanted: &Expr| seen.iter().any(|v| **v == *wanted);
            match &subject {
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

        let mut values = arms.iter().map(|(_, value)| value).chain(otherwise);
        let first = values.next().ok_or("'match' is empty")?;
        let result = self.type_of(first)?;
        if result == Ty::Void {
            return Err("a 'case' must give a value".into());
        }
        for value in values {
            self.check_value(&result, value, "case")?;
        }
        Ok(result)
    }

    // A case is a literal, an enum value or a constant
    fn check_pattern(&self, subject: &Ty, value: &Expr) -> Checked {
        let fixed = match value {
            Expr::Int(_) | Expr::Str(_) | Expr::Char(_) | Expr::Bool(_) => true,
            Expr::Unary(UnaryOp::Neg, inner) => matches!(**inner, Expr::Int(_)),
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

    fn declare(&mut self, name: &str, ty: Ty) -> Checked {
        if name == "Console" || name == "Math" {
            return Err(format!("'{name}' is a built-in name"));
        }
        if self.variables[self.scope_start..].iter().any(|v| v.name == name) {
            return Err(format!("'{name}' is already declared in this block"));
        }
        if ty == Ty::Void {
            return Err(format!("'{name}' cannot be Void"));
        }
        self.variables.push(Variable { name: name.to_string(), ty });
        Ok(())
    }

    fn lookup(&self, name: &str) -> Result<Ty, String> {
        self.variables.iter().rev().find(|v| v.name == name)
            .map(|v| v.ty.clone())
            .ok_or_else(|| format!("'{name}' is not declared"))
    }

    fn function(&mut self, f: &Function, constructor: bool) -> Checked {
        self.line = f.line;
        let returns = if constructor {
            if f.returns.name != "Self" {
                return Err("a constructor is declared 'as Self'".into());
            }
            Ty::Void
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
        if constructor && self.class.map_or(false, |c| c.def.parent.is_some()) {
            self.super_call(&f.body)?;
            skip = 1;
        }
        self.block(&f.body[skip..])?;
        if returns != Ty::Void && !always_returns(&f.body) {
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

    fn block(&mut self, body: &[Stmt]) -> Checked {
        let outer = self.scope_start;
        self.scope_start = self.variables.len();
        for s in body {
            self.statement(s)?;
        }
        self.variables.truncate(self.scope_start);
        self.scope_start = outer;
        Ok(())
    }

    fn condition(&mut self, e: &Expr) -> Checked {
        let found = self.type_of(e)?;
        same(&Ty::Bool, &found, "condition")
    }

    fn statement(&mut self, s: &Stmt) -> Checked {
        self.line = s.line;
        match &s.kind {
            StmtKind::Var { name, ty, value } => {
                let ty = match (ty, value) {
                    (Some(t), value) => {
                        let declared = self.resolve(t)?;
                        if let Some(v) = value {
                            self.check_value(&declared, v, name)?;
                        }
                        declared
                    }
                    (None, Some(v)) => self.type_of(v)?,
                    (None, None) => return Err(format!("'{name}' needs a type or a value")),
                };
                self.declare(name, ty)?;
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
                self.declare(name, ty)?;
            }
            StmtKind::Assign { target, op, value } => {
                if self.is_constant_target(target) {
                    return Err("a constant cannot be changed".into());
                }
                match target {
                    Expr::Field(object, _) => self.check_owner(object)?,
                    Expr::Index(array, _) => self.check_mutable(array)?,
                    _ => {}
                }
                let target = self.type_of(target)?;
                self.check_value(&target, value, "assignment")?;
                let allowed = match op {
                    AssignOp::Set => true,
                    AssignOp::Add => matches!(target, Ty::Int | Ty::Float | Ty::Str),
                    AssignOp::Sub => matches!(target, Ty::Int | Ty::Float),
                };
                if !allowed {
                    return Err(format!("this operator does not work on {target}"));
                }
            }
            StmtKind::If { branches, otherwise } => {
                for (condition, body) in branches {
                    self.condition(condition)?;
                    self.block(body)?;
                }
                self.block(otherwise)?;
            }
            StmtKind::While { condition, body } => {
                self.condition(condition)?;
                self.block(body)?;
            }
            StmtKind::For { name, from, to, body, .. } => {
                for bound in [from, to] {
                    let found = self.type_of(bound)?;
                    same(&Ty::Int, &found, "range")?;
                }
                let outer = self.scope_start;
                let mark = self.variables.len();
                self.scope_start = mark;
                self.declare(name, Ty::Int)?;
                self.block(body)?;
                self.variables.truncate(mark);
                self.scope_start = outer;
            }
            StmtKind::Return(value) => {
                let expected = self.returns.clone().ok_or("'return' outside a function")?;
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
            StmtKind::Expr(e) => {
                self.type_of(e)?;
            }
            StmtKind::Break | StmtKind::Continue => {}
            StmtKind::GroupAssign { fields, values } => {
                let class = self.class.ok_or("group assignment is only for methods")?;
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

    fn type_of(&self, e: &Expr) -> Result<Ty, String> {
        Ok(match e {
            Expr::Int(_) => Ty::Int,
            Expr::Float(_) => Ty::Float,
            Expr::Bool(_) => Ty::Bool,
            Expr::Char(_) => Ty::Char,
            Expr::Str(_) => Ty::Str,
            Expr::Interpolation(parts) => {
                for part in parts {
                    if matches!(self.type_of(part)?, Ty::Void | Ty::Object(_) | Ty::Array(_)) {
                        return Err("this value cannot be used in a string".into());
                    }
                }
                Ty::Str
            }
            Expr::Name(name) => match (self.lookup(name), self.globals.consts.get(name.as_str())) {
                (Ok(ty), _) => ty,
                (Err(_), Some(field)) => {
                    self.globals.owners.borrow_mut()
                        .insert(e as *const Expr, "const".into());
                    self.resolve(&field.ty)?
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
                for item in rest {
                    self.check_value(&element, item, "array element")?;
                }
                Ty::Array(Box::new(element))
            }
            Expr::Index(array, index) => {
                let found = self.type_of(index)?;
                same(&Ty::Int, &found, "index")?;
                match self.type_of(array)? {
                    Ty::Array(element) => *element,
                    other => return Err(format!("{other} cannot be indexed")),
                }
            }
            Expr::ResultValue => self.result.clone()
                .ok_or("'result' is only for 'ensures' of a non-Void function")?,
            Expr::Old(inner) => {
                if !self.in_ensures {
                    return Err("'old' is only allowed in 'ensures'".into());
                }
                self.type_of(inner)?
            }
            Expr::Unary(op, inner) => {
                let ty = self.type_of(inner)?;
                match (op, ty) {
                    (UnaryOp::Not, Ty::Bool) => Ty::Bool,
                    (UnaryOp::Neg, t @ (Ty::Int | Ty::Float)) => t,
                    (_, t) => return Err(format!("this operator does not work on {t}")),
                }
            }
            Expr::Binary(left, op, right) => {
                use BinaryOp::*;
                let left = self.type_of(left)?;
                let right = self.type_of(right)?;
                // A parent and a child object may be compared
                let related = matches!(op, Eq | NotEq)
                    && (self.fits(&left, &right, "").is_ok()
                        || self.fits(&right, &left, "").is_ok());
                if !related {
                    same(&left, &right, "both sides")?;
                }
                let (allowed, result) = match op {
                    And | Or => (left == Ty::Bool, Ty::Bool),
                    Eq | NotEq => (!matches!(left, Ty::Void | Ty::Array(_)), Ty::Bool),
                    Less | LessEq | Greater | GreaterEq => {
                        (matches!(left, Ty::Int | Ty::Float | Ty::Char | Ty::Str), Ty::Bool)
                    }
                    Add => (matches!(left, Ty::Int | Ty::Float | Ty::Str), left.clone()),
                    Sub | Mul | Div | Rem => (matches!(left, Ty::Int | Ty::Float), left.clone()),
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
            Expr::SelfRef => {
                let class = self.class.ok_or("'self' is only for methods")?;
                Ty::Object(class.def.name.clone())
            }
            Expr::Field(object, name) if self.type_name(object).is_some() => {
                let owner = self.type_name(object).ok_or("not a type")?;
                self.type_member(e, owner, name)?
            }
            Expr::Field(object, name) => {
                // "self.field" is always allowed, even in a restricted constructor
                let class = if **object == Expr::SelfRef {
                    let class = self.class.ok_or("'self' is only for methods")?;
                    self.globals.owners.borrow_mut()
                        .insert(e as *const Expr, class.def.name.clone());
                    class
                } else if matches!(self.type_of(object)?, Ty::Array(_)) {
                    if name != "length" {
                        return Err(format!("an array has no '{name}'"));
                    }
                    self.mark_array(e);
                    return Ok(Ty::Int);
                } else {
                    self.member_class(e, object)?
                };
                let (_, field, owner) = class.field(name)
                    .ok_or_else(|| format!("no field '{name}' in '{}'", class.def.name))?;
                self.private_check(owner, field.public, name)?;
                self.resolve(&field.ty)?
            }
            Expr::New { class, args } => {
                let found = self.globals.classes.get(class.as_str())
                    .ok_or_else(|| format!("unknown class '{class}'"))?;
                match found.constructor() {
                    Some(m) => {
                        self.private_check(found.def, m.public, class)?;
                        self.arguments(&m.function, args)?;
                    }
                    None if args.is_empty() => {}
                    None => return Err(format!("'{class}' takes no arguments")),
                }
                Ty::Object(class.clone())
            }
            Expr::Call(callee, args) if is_approx_equal(callee) => {
                if !self.globals.math {
                    return Err("Math needs: import Nawa.Math;".into());
                }
                if args.len() != 2 || args.iter().any(|a| a.name.is_some()) {
                    return Err("'Math.approxEqual' takes two Float values".into());
                }
                for arg in args {
                    let found = self.type_of(&arg.value)?;
                    same(&Ty::Float, &found, "Math.approxEqual")?;
                }
                Ty::Bool
            }
            Expr::Call(callee, args) if is_console(callee) => {
                let [arg] = args.as_slice() else {
                    return Err("'Console.writeLine' takes one value".into());
                };
                if arg.name.is_some() {
                    return Err("'Console.writeLine' takes no named arguments".into());
                }
                if matches!(self.type_of(&arg.value)?, Ty::Void | Ty::Object(_) | Ty::Array(_)) {
                    return Err("this value cannot be printed".into());
                }
                Ty::Void
            }
            Expr::Call(callee, args) if self.is_array_call(callee) => {
                let Expr::Field(object, name) = &**callee else {
                    return Err("this cannot be called".into());
                };
                let Ty::Array(element) = self.type_of(object)? else {
                    return Err("not an array".into());
                };
                if name != "add" {
                    return Err(format!("an array has no method '{name}'"));
                }
                let [arg] = args.as_slice() else {
                    return Err("'add' takes one value".into());
                };
                if arg.name.is_some() {
                    return Err("'add' takes no named arguments".into());
                }
                self.check_mutable(object)?;
                self.check_value(&element, &arg.value, "add")?;
                self.mark_array(callee);
                Ty::Void
            }
            Expr::Call(callee, args) => {
                let f: &Function = match &**callee {
                    Expr::Name(name) => self.globals.functions.get(name.as_str()).copied()
                        .ok_or_else(|| format!("unknown function '{name}'"))?,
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
                self.arguments(f, args)?;
                // "resolve" reports "Self" as unknown, so it cannot be returned here
                self.resolve(&f.returns)?
            }
            _ => return Err("this expression is not supported yet".into()),
        })
    }
}

fn is_constant(e: &Expr) -> bool {
    match e {
        Expr::Int(_) | Expr::Float(_) | Expr::Str(_) | Expr::Char(_) | Expr::Bool(_) => true,
        Expr::Unary(UnaryOp::Neg, inner) => matches!(**inner, Expr::Int(_) | Expr::Float(_)),
        Expr::Array(items) => items.iter().all(is_constant),
        Expr::Field(object, _) => matches!(**object, Expr::Name(_)), // An enum value
        _ => false,
    }
}

// Values are literals of the base type, and no two are the same
fn check_enum(e: &Enum) -> Checked {
    for (index, (name, value)) in e.members.iter().enumerate() {
        let fits = matches!(
            (e.base.name.as_str(), value),
            ("String", Expr::Str(_)) | ("Char", Expr::Char(_)) | ("Int", Expr::Int(_))
        );
        if !fits || e.base.of.is_some() {
            return Err(format!("'{name}' is not a {} value", e.base.name));
        }
        if e.members[..index].iter().any(|(n, v)| n == name || v == value) {
            return Err(format!("'{name}' repeats a name or a value in '{}'", e.name));
        }
    }
    Ok(())
}
