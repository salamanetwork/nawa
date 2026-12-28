// expand.rs: macros. A macro call is replaced by a copy of the macro's body with
// the arguments put in place of the parameters. This happens on the tree, not on
// the text (so it is not like the C preprocessor): an argument stays one whole
// expression, and "double!(1 + 2)" cannot turn into "1 + 2 * 2".
//
// The copy is "hygienic": a variable declared inside the macro is renamed to
// "name#3", which no program can write, so it cannot collide with the caller's
// variables.

// Macro expansion: works on the AST, before type checking.
use crate::ast::*;
use crate::visit::{self, Visit};
use std::collections::{HashMap, HashSet};

type Error = (usize, String); // Line and message
type Expanded = Result<(), Error>;

struct Expander {
    dry: bool, // Trying a macro out: its arguments stand for nothing
    macros: HashMap<String, Macro>,
    types: HashSet<String>, // Names a macro body may use freely
    active: Vec<String>,    // Macros being expanded, to stop recursion
    counter: usize,         // Makes the names of macro locals unique
}

// "a" is the lifetime of borrowed names: they live as long as the macro definition
// What to change inside one copy of a macro body
struct Rewrite<'a> {
    dry: bool, // Trying a macro out: its arguments stand for nothing
    args: HashMap<&'a str, Expr>,
    renames: HashMap<String, String>,
    types: &'a HashSet<String>,
    line: usize, // Errors point at the call
}

// "types" are the names a macro body may mention although it did not declare them
pub fn expand(program: &mut Program) -> Expanded {
    let mut types: HashSet<String> = program.classes.iter().map(|c| c.name.clone()).collect();
    types.extend(program.enums.iter().map(|e| e.name.clone()));
    types.extend(program.consts.iter().map(|c| c.name.clone()));
    let mut macros = HashMap::new();
    let mut definitions = Vec::new(); // In the order they were written
    for m in std::mem::take(&mut program.macros) {
        let line = m.line;
        let name = m.name.clone();
        definitions.push((name.clone(), m.params.len(), line));
        // insert gives back the old value, so "was there one already?" costs nothing
        if macros.insert(name.clone(), m).is_some() {
            return Err((line, format!("macro '{name}' is defined twice")));
        }
    }

    let mut expander = Expander { macros, types, active: Vec::new(), counter: 0, dry: true };

    // A macro that is never called would never be looked at, and a mistake in it
    // would hide until the day someone calls it. So each one is expanded once with
    // "false" for every argument, and the result thrown away. They are taken in
    // the order written, so the same mistake is always the one reported
    for (name, count, line) in definitions {
        let dummy = vec![Arg { name: None, value: Expr::Bool(false) }; count];
        expander.call(&name, &dummy, line)?;
    }
    expander.dry = false;

    expander.block(&mut program.statements)?;
    for test in &mut program.tests {
        expander.block(&mut test.body)?;
    }
    for f in &mut program.functions {
        expander.block(&mut f.body)?;
    }
    for extension in &mut program.extensions {
        for m in &mut extension.methods {
            expander.block(&mut m.function.body)?;
        }
    }
    for class in &mut program.classes {
        for m in class.methods.iter_mut().chain(class.static_methods.iter_mut()) {
            expander.block(&mut m.function.body)?;
        }
    }
    for interface in &mut program.interfaces {
        for f in &mut interface.methods {
            expander.block(&mut f.body)?;
        }
    }
    // The loops above walk statements only. A macro call inside a lambda sits
    // inside an expression, so a visitor finds every lambda and expands its body
    // Macro calls inside function values
    let mut inner = InLambdas { expander, error: None };
    visit::block(&mut inner, &mut program.statements);
    program.tests.iter_mut().for_each(|f| visit::function(&mut inner, f));
    program.functions.iter_mut().for_each(|f| visit::function(&mut inner, f));
    program.classes.iter_mut().for_each(|c| visit::class(&mut inner, c));
    for interface in &mut program.interfaces {
        interface.methods.iter_mut().for_each(|f| visit::function(&mut inner, f));
    }
    for extension in &mut program.extensions {
        for m in &mut extension.methods {
            visit::function(&mut inner, &mut m.function);
        }
    }
    inner.error.map_or(Ok(()), Err)
}

struct InLambdas {
    expander: Expander,
    error: Option<Error>,
}

impl Visit for InLambdas {
    fn expr(&mut self, e: &mut Expr) {
        if let Expr::Lambda(lambda) = e {
            if let Err(error) = self.expander.block(&mut lambda.body) {
                self.error.get_or_insert(error);
            }
        }
    }
}

impl Expander {
    // Replaces every macro call in a list of statements
    fn block(&mut self, body: &mut [Stmt]) -> Expanded {
        for s in body {
            match &mut s.kind {
                // The call statement becomes a Block holding the copy, in the same place
                StmtKind::MacroCall { name, args } => {
                    let expanded = self.call(name, args, s.line)?;
                    s.kind = StmtKind::Block(expanded);
                }
                StmtKind::If { branches, otherwise } => {
                    for (_, b) in branches {
                        self.block(b)?;
                    }
                    self.block(otherwise)?;
                }
                StmtKind::While { body, .. }
                | StmtKind::For { body, .. }
                | StmtKind::ForEach { body, .. }
                | StmtKind::Block(body) => self.block(body)?,
                StmtKind::Defer(deferred) => self.block(std::slice::from_mut(&mut **deferred))?,
                StmtKind::Match { arms, otherwise, .. } => {
                    for (_, b) in arms {
                        self.block(b)?;
                    }
                    if let Some(b) = otherwise {
                        self.block(b)?;
                    }
                }
                StmtKind::Try { body, catches } => {
                    self.block(body)?;
                    for c in catches {
                        self.block(&mut c.body)?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    // One expansion. It is recursive: the copy may call further macros
    fn call(&mut self, name: &str, args: &[Arg], line: usize) -> Result<Vec<Stmt>, Error> {
        let definition = self.macros.get(name).cloned()
            .ok_or_else(|| (line, format!("unknown macro '{name}' (echo! needs: import Nawa.IO;)")))?;
        // "active" is the chain of macros being expanded; a repeat would never end
        if self.active.iter().any(|a| a == name) {
            return Err((line, format!("macro '{name}' calls itself")));
        }
        if args.len() != definition.params.len() || args.iter().any(|a| a.name.is_some()) {
            return Err((
                line,
                format!("'{name}' takes {} plain argument(s)", definition.params.len()),
            ));
        }

        // A fresh copy each time: the definition itself is never changed
        let mut body = definition.body.clone();
        // Hygiene: locals of the macro get names that user code cannot write
        let mut declared = Vec::new();
        locals(&body, &mut declared);
        // Every expansion gets its own number, so two calls get different local names
        self.counter += 1;
        let mut renames = HashMap::new();
        for local in declared {
            if definition.params.contains(&local) {
                return Err((line, format!("'{local}' is both a parameter and a variable")));
            }
            let unique = format!("{local}#{}", self.counter);
            renames.insert(local, unique);
        }
        let copy = Rewrite {
            args: definition.params.iter().map(String::as_str)
                .zip(args.iter().map(|a| a.value.clone()))
                .collect(),
            renames,
            types: &self.types,
            line,
            dry: self.dry,
        };
        copy.block(&mut body, 0)?;
        drop(copy);

        // A macro may use other macros
        self.active.push(name.to_string());
        self.block(&mut body)?;
        self.active.pop();
        Ok(body)
    }
}

// Collected before rewriting, because a name may be used above its "var" (loops)
// The names declared anywhere in a macro body
fn locals(body: &[Stmt], found: &mut Vec<String>) {
    for s in body {
        match &s.kind {
            StmtKind::Var { name, .. } | StmtKind::Const { name, .. } => found.push(name.clone()),
            StmtKind::Unpack { names, .. } => found.extend(names.iter().cloned()),
            StmtKind::For { name, body, .. } | StmtKind::ForEach { name, body, .. } => {
                found.push(name.clone());
                locals(body, found);
            }
            StmtKind::While { body, .. } => locals(body, found),
            StmtKind::Match { arms, otherwise, .. } => {
                arms.iter().for_each(|(_, b)| locals(b, found));
                otherwise.iter().for_each(|b| locals(b, found));
            }
            StmtKind::Try { body, catches } => {
                locals(body, found);
                for c in catches {
                    found.push(c.name.clone());
                    locals(&c.body, found);
                }
            }
            StmtKind::If { branches, otherwise } => {
                branches.iter().for_each(|(_, b)| locals(b, found));
                locals(otherwise, found);
            }
            _ => {}
        }
    }
}

impl Rewrite<'_> {
    fn fail<T>(&self, message: &str) -> Result<T, Error> {
        Err((self.line, message.to_string()))
    }

    fn rename(&self, name: &mut String) {
        if let Some(new) = self.renames.get(name.as_str()) {
            *name = new.clone();
        }
    }

    // "loops" counts the loops opened inside the macro. "break" is allowed only for
    // those: leaving a loop of the CALLER would be a jump the reader cannot see
    fn block(&self, body: &mut [Stmt], loops: usize) -> Expanded {
        for s in body {
            // Every copied statement takes the line of the call, so errors point there
            s.line = self.line;
            match &mut s.kind {
                StmtKind::Var { name, value, .. } => {
                    self.rename(name);
                    if let Some(v) = value {
                        self.expr(v)?;
                    }
                }
                StmtKind::Throw(value) | StmtKind::Assert(value) => self.expr(value)?,
                StmtKind::Try { body, catches } => {
                    self.block(body, loops)?;
                    for c in catches {
                        c.line = self.line;
                        self.rename(&mut c.name);
                        self.block(&mut c.body, loops)?;
                    }
                }
                StmtKind::Unpack { names, value } => {
                    names.iter_mut().for_each(|n| self.rename(n));
                    self.expr(value)?;
                }
                StmtKind::Const { name, value, .. } => {
                    self.rename(name);
                    self.expr(value)?;
                }
                StmtKind::If { branches, otherwise } => {
                    for (condition, b) in branches {
                        self.expr(condition)?;
                        self.block(b, loops)?;
                    }
                    self.block(otherwise, loops)?;
                }
                StmtKind::While { condition, body } => {
                    self.expr(condition)?;
                    self.block(body, loops + 1)?;
                }
                StmtKind::For { name, from, to, step, body, .. } => {
                    self.rename(name);
                    self.expr(from)?;
                    self.expr(to)?;
                    if let Some(step) = step {
                        self.expr(step)?;
                    }
                    self.block(body, loops + 1)?;
                }
                StmtKind::ForEach { name, items, body } => {
                    self.rename(name);
                    self.expr(items)?;
                    self.block(body, loops + 1)?;
                }
                StmtKind::Assign { target, value, .. } => {
                    self.expr(target)?;
                    // An argument may have taken the place of the name
                    let place = matches!(target, Expr::Name(_) | Expr::Field(..) | Expr::Index(..));
                    if !place && !self.dry {
                        return self.fail("cannot assign to this expression");
                    }
                    self.expr(value)?;
                }
                StmtKind::Expr(e) => self.expr(e)?,
                StmtKind::MacroCall { args, .. } => {
                    for a in args {
                        self.expr(&mut a.value)?;
                    }
                }
                StmtKind::Block(body) => self.block(body, loops)?,
                StmtKind::Defer(deferred) => {
                    self.block(std::slice::from_mut(&mut **deferred), loops)?;
                }
                StmtKind::Match { subject, arms, otherwise } => {
                    self.expr(subject)?;
                    for (arm, b) in arms {
                        for pattern in &mut arm.patterns {
                            match pattern {
                                Pattern::Value(value) | Pattern::Test(value) => self.expr(value)?,
                                Pattern::Range(from, to) => {
                                    self.expr(from)?;
                                    self.expr(to)?;
                                }
                            }
                        }
                        if let Some(guard) = &mut arm.guard {
                            self.expr(guard)?;
                        }
                        self.block(b, loops)?;
                    }
                    if let Some(b) = otherwise {
                        self.block(b, loops)?;
                    }
                }
                StmtKind::Break | StmtKind::Continue if loops > 0 => {}
                StmtKind::Break
                | StmtKind::Continue
                | StmtKind::Return(_)
                | StmtKind::GroupAssign { .. } => {
                    return self.fail("a macro cannot use 'self', 'return' or leave a loop");
                }
            }
        }
        Ok(())
    }

    fn expr(&self, e: &mut Expr) -> Expanded {
        match e {
            // A name in the body is one of three things: a parameter (becomes the argument),
            // a local of the macro (renamed), or a type. Anything else would silently mean
            // "whatever the caller happens to have", so it is refused
            Expr::Name(name) => {
                if let Some(argument) = self.args.get(name.as_str()) {
                    *e = argument.clone(); // The caller's code is left as it is
                } else if let Some(new) = self.renames.get(name.as_str()) {
                    *name = new.clone();
                } else if !self.types.contains(name.as_str()) {
                    let message = format!("a macro cannot use the outside variable '{name}'");
                    return self.fail(&message);
                }
            }
            Expr::SelfRef | Expr::Super => return self.fail("a macro cannot use 'self'"),
            Expr::Lambda(_) => return self.fail("a macro cannot create a function value"),
            Expr::Call(callee, args) => {
                if !matches!(**callee, Expr::Name(_)) {
                    self.expr(callee)?; // A plain name here is a function
                }
                for a in args {
                    self.expr(&mut a.value)?;
                }
            }
            Expr::New { args, .. } => {
                for a in args {
                    self.expr(&mut a.value)?;
                }
            }
            Expr::Old(x) | Expr::Spawn(x) | Expr::Try(x) | Expr::Unary(_, x) | Expr::Field(x, _) | Expr::Is(x, _) => self.expr(x)?,
            Expr::Range(a, b, step, _) => {
                self.expr(a)?;
                self.expr(b)?;
                if let Some(step) = step {
                    self.expr(step)?;
                }
            }
            Expr::Slice(a, b, c, _) => {
                self.expr(a)?;
                self.expr(b)?;
                self.expr(c)?;
            }
            Expr::Binary(a, _, b) | Expr::Index(a, b) | Expr::Coalesce(a, b) | Expr::Safe(a, b) => {
                self.expr(a)?;
                self.expr(b)?;
            }
            Expr::Match { subject, arms, otherwise } => {
                self.expr(subject)?;
                for arm in arms {
                    for pattern in &mut arm.patterns {
                        match pattern {
                            Pattern::Value(v) | Pattern::Test(v) => self.expr(v)?,
                            Pattern::Range(a, b) => {
                                self.expr(a)?;
                                self.expr(b)?;
                            }
                        }
                    }
                    if let Some(guard) = &mut arm.guard {
                        self.expr(guard)?;
                    }
                    self.expr(&mut arm.value)?;
                }
                if let Some(value) = otherwise {
                    self.expr(value)?;
                }
            }
            Expr::Map(pairs) => {
                for (key, value) in pairs {
                    self.expr(key)?;
                    self.expr(value)?;
                }
            }
            Expr::Array(items) | Expr::Interpolation(items) | Expr::Tuple(items) => {
                for item in items {
                    self.expr(item)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}
