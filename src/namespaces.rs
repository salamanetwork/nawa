// "import shop.Order as o;" gives the file's declarations a name of their own.
// A module that every importer names with "as" keeps them apart, as
// "shop.Order.total"; "o.total" reaches them. A module that any file imports
// without "as" shares its names as before, and "o.total" still works.
use crate::ast::*;
use crate::visit::{self, Visit};
use std::collections::{HashMap, HashSet};

// Cases such as "Shape.Circle" are left out: they follow their enum "Shape"
/// The names a file declares
pub fn declared(part: &Program) -> HashSet<String> {
    part.functions.iter().map(|f| &f.name)
        .chain(part.classes.iter().map(|c| &c.name).filter(|n| !n.contains('.')))
        .chain(part.interfaces.iter().map(|i| &i.name))
        .chain(part.enums.iter().map(|e| &e.name))
        .chain(part.consts.iter().map(|c| &c.name))
        .cloned()
        .collect()
}

// What is known about one imported file
pub struct Module {
    pub names: HashSet<String>,
    pub apart: bool, // Every import of it has an "as"
}

// The visitor that renames. There are no namespace objects at run time: after
// this pass a declaration kept apart is simply CALLED "shop.Order.total"
struct Names<'a> {
    own: HashMap<String, String>, // What the file declares, if it is kept apart
    aliases: HashMap<&'a str, &'a str>, // alias -> module
    modules: &'a HashMap<String, Module>,
    locals: HashSet<String>, // Of the function being walked: they win
    line: usize,
    error: Option<(usize, String)>,
}

impl Names<'_> {
    // Records the error and goes on: a visitor cannot return early
    // "o.x" where "o" is an alias: what "x" is called
    fn member(&mut self, alias: &str, name: &str) -> String {
        let module = self.aliases[alias];
        let info = &self.modules[module];
        if !info.names.contains(name) {
            let message = format!("module '{module}' has no '{name}'");
            self.error.get_or_insert((self.line, message));
        }
        if info.apart { format!("{module}.{name}") } else { name.to_string() }
    }

    // First an alias at the front ("o.Item"), then a name of this same file
    // A name where a type or a class is written
    fn rename(&mut self, name: &mut String) {
        if let Some((head, rest)) = name.split_once('.') {
            if self.aliases.contains_key(head) {
                let (first, rest) = match rest.split_once('.') {
                    Some((first, rest)) => (first.to_string(), format!(".{rest}")),
                    None => (rest.to_string(), String::new()),
                };
                let head = head.to_string();
                *name = self.member(&head, &first) + &rest;
                return;
            }
        }
        // "Shape.Circle" goes with "Shape"
        let (head, rest) = name.split_at(name.find('.').unwrap_or(name.len()));
        if let Some(full) = self.own.get(head) {
            *name = format!("{full}{rest}");
        }
    }

    // Locals are collected first, because inside a function a variable named like a
    // top-level declaration or like an alias wins
    fn function(&mut self, f: &mut Function) {
        self.locals = locals(f);
        visit::function(self, f);
        f.errors.iter_mut().for_each(|e| self.rename(e));
        self.locals.clear();
    }
}

impl Visit for Names<'_> {
    fn line(&mut self, line: usize) {
        self.line = line;
    }

    fn ty(&mut self, t: &mut Type) {
        self.rename(&mut t.name);
    }

    fn expr(&mut self, e: &mut Expr) {
        match e {
            Expr::Name(name) if !self.locals.contains(name.as_str()) => {
                if let Some(full) = self.own.get(name.as_str()) {
                    *name = full.clone();
                }
            }
            Expr::New { class, .. } => self.rename(class),
            Expr::Generic(name, _) => self.rename(name),
            // "o.total" was parsed as a field of "o"; with "o" an alias it is one name
            Expr::Field(object, name) => {
                let Expr::Name(alias) = &**object else { return };
                if self.aliases.contains_key(alias.as_str()) && !self.locals.contains(alias) {
                    let alias = alias.clone();
                    *e = Expr::Name(self.member(&alias, name));
                }
            }
            _ => {}
        }
    }
}

// It collects names anywhere in the function, not per block: simpler, and the
// only effect is that such a name is never renamed
// Every name a function declares anywhere in it
pub fn locals(f: &Function) -> HashSet<String> {
    struct Find(HashSet<String>);
    impl Visit for Find {
        fn expr(&mut self, e: &mut Expr) {
            match e {
                Expr::Lambda(lambda) => {
                    self.0.extend(lambda.params.iter().map(|p| p.name.clone()));
                    statements(&lambda.body, &mut self.0);
                }
                Expr::Match { arms, .. } => arms.iter().for_each(|a| binds(a, &mut self.0)),
                _ => {}
            }
        }
    }
    let mut found = Find(f.params.iter().map(|p| p.name.clone()).collect());
    visit::function(&mut found, &mut f.clone());
    statements(&f.body, &mut found.0);
    found.0
}

// "case Circle(r)" declares "r"
fn binds(arm: &Arm, into: &mut HashSet<String>) {
    for pattern in &arm.patterns {
        if let Pattern::Value(Expr::Call(_, args)) = pattern {
            for arg in args {
                if let Expr::Name(name) = &arg.value {
                    into.insert(name.clone());
                }
            }
        }
    }
}

fn statements(body: &[Stmt], into: &mut HashSet<String>) {
    for s in body {
        match &s.kind {
            StmtKind::Var { name, .. } | StmtKind::Const { name, .. } => {
                into.insert(name.clone());
            }
            StmtKind::Unpack { names, .. } => into.extend(names.iter().cloned()),
            StmtKind::For { name, body, .. } | StmtKind::ForEach { name, body, .. } => {
                into.insert(name.clone());
                statements(body, into);
            }
            StmtKind::While { body, .. } | StmtKind::Block(body) => statements(body, into),
            StmtKind::If { branches, otherwise } => {
                branches.iter().for_each(|(_, b)| statements(b, into));
                statements(otherwise, into);
            }
            StmtKind::Try { body, catches } => {
                statements(body, into);
                for c in catches {
                    into.insert(c.name.clone());
                    statements(&c.body, into);
                }
            }
            StmtKind::Match { arms, otherwise, .. } => {
                for (arm, body) in arms {
                    binds(arm, into);
                    statements(body, into);
                }
                otherwise.iter().for_each(|b| statements(b, into));
            }
            _ => {}
        }
    }
}

/// Rewrites one file. "module" is its name (none for the main file), "imports"
/// what it imports as (module, alias).
pub fn resolve(
    part: &mut Program,
    module: Option<&str>,
    imports: &[(String, Option<String>)],
    modules: &HashMap<String, Module>,
) -> Result<(), (usize, String)> {
    // The main file (module None) and shared modules rename nothing of their own
    let own = match module.and_then(|m| modules.get(m).map(|info| (m, info))) {
        Some((module, info)) if info.apart => info.names.iter()
            .map(|n| (n.clone(), format!("{module}.{n}")))
            .collect(),
        _ => HashMap::new(),
    };
    let aliases: HashMap<&str, &str> = imports.iter()
        .filter_map(|(m, a)| Some((a.as_deref()?, m.as_str())))
        .collect();
    // The usual case: no "as" anywhere, so no walk at all
    if own.is_empty() && aliases.is_empty() {
        return Ok(());
    }
    let mut names = Names {
        own, aliases, modules, locals: HashSet::new(), line: 1, error: None,
    };
    for class in &mut part.classes {
        let constructor = class.name.clone();
        names.line = class.line;
        names.rename(&mut class.name);
        class.parent.iter_mut().for_each(|p| names.rename(p));
        class.implements.iter_mut().chain(&mut class.cases).for_each(|n| names.rename(n));
        for contract in &mut class.invariants {
            visit::expr(&mut names, &mut contract.condition);
        }
        for field in class.fields.iter_mut().chain(&mut class.statics) {
            visit::field(&mut names, field);
        }
        for m in class.methods.iter_mut().chain(&mut class.static_methods) {
            // The constructor is the method named like its class, so it is renamed with it
            if m.function.name == constructor {
                m.function.name = class.name.clone();
            }
            names.function(&mut m.function);
        }
    }
    for i in &mut part.interfaces {
        names.rename(&mut i.name);
        i.parents.iter_mut().for_each(|p| names.rename(p));
        i.methods.iter_mut().for_each(|f| names.function(f));
    }
    for f in &mut part.functions {
        names.line = f.line;
        names.rename(&mut f.name);
        names.function(f);
    }
    part.tests.iter_mut().for_each(|f| names.function(f));
    for e in &mut part.enums {
        names.rename(&mut e.name);
    }
    for c in &mut part.consts {
        names.rename(&mut c.name);
        visit::field(&mut names, c);
    }
    for extension in &mut part.extensions {
        visit::ty(&mut names, &mut extension.target);
        extension.methods.iter_mut().for_each(|m| names.function(&mut m.function));
    }
    // Parameters and locals of a macro are never renamed
    for m in &mut part.macros {
        names.locals = m.params.iter().cloned().collect();
        statements(&m.body, &mut names.locals);
        visit::block(&mut names, &mut m.body);
        names.locals.clear();
    }
    statements(&part.statements, &mut names.locals);
    visit::block(&mut names, &mut part.statements);
    names.error.map_or(Ok(()), Err)
}
