// The other names of types. "Integer" becomes "Int", and a sized type gets a
// name no program can write ("#Byte"), so later steps need not know whether
// it was asked for.
use crate::ast::*;
use crate::limits::Limit;
use crate::visit::{self, Visit};
use std::collections::{HashMap, HashSet};

// Pairs of (what may be written, what it means)
// Always there
const CORE: [(&str, &str); 5] = [
    ("Integer", "Int"),
    ("Double", "Float"),
    ("Boolean", "Bool"),
    ("Character", "Char"),
    ("Byte", "#Byte"),
];

// Behind "import Nawa.Types.*;"
const MORE: [(&str, &str); 21] = [
    ("Bit", "#Bit"),
    ("Short", "#Short"),
    ("Word", "#Word"),
    ("Real", "Float"),
    ("Long", "Int"),
    ("Int8", "#Int8"),
    ("Int32", "#Int32"),
    ("Int64", "Int"),
    ("Float32", "#Float32"),
    ("Float64", "Float"),
    ("SignedInteger", "Int"),
    ("UnsignedInteger", "#UnsignedInteger64"),
    ("SignedInteger32", "#Int32"),
    ("UnsignedInteger32", "#UnsignedInteger32"),
    ("SignedInteger64", "Int"),
    ("UnsignedInteger64", "#UnsignedInteger64"),
    ("WideCharacter", "#WideCharacter"),
    ("AnsiCharacter", "#AnsiCharacter"),
    ("ShortString", "#ShortString"),
    ("WideString", "String"),
    ("AnsiString", "#AnsiString"),
];

/// For the message about an unknown type
pub fn hint(name: &str) -> &'static str {
    if MORE.iter().any(|(n, _)| *n == name) {
        "; write: import Nawa.Types.*;"
    } else {
        ""
    }
}

/// "#Byte" stands for Limit::Byte
pub fn limit(written: &str) -> Option<Limit> {
    Limit::named(written.strip_prefix('#')?)
}

// A visitor that replaces type names everywhere in the tree
struct Rename {
    own: HashSet<String>, // The program's names win
    aliases: HashMap<String, Type>,
    more: bool,
}

impl Rename {
    fn name(&self, name: &mut String) {
        if self.own.contains(name) {
            return;
        }
        let more = self.more.then_some(&MORE[..]).unwrap_or_default();
        if let Some((_, to)) = CORE.iter().chain(more).find(|(from, _)| from == name) {
            *name = to.to_string();
        }
    }
}

impl Rename {
    // "type Name = ...": the type it stands for takes its place
    fn alias(&self, t: &mut Type) {
        let Some(meant) = self.aliases.get(&t.name) else {
            return;
        };
        if t.of.is_none() && t.items.is_empty() {
            let nullable = t.nullable || meant.nullable;
            *t = meant.clone();
            t.nullable = nullable;
        }
    }
}

impl Visit for Rename {
    fn ty(&mut self, t: &mut Type) {
        self.alias(t);
        self.name(&mut t.name);
    }

    fn expr(&mut self, e: &mut Expr) {
        // "new Name()" where Name is another name of a class
        if let Expr::New { class, of, .. } = e {
            if let Some(meant) = self.aliases.get(class.as_str()).filter(|_| of.is_empty()) {
                *class = meant.name.clone();
                *of = meant.of.iter().map(|t| (**t).clone()).chain(meant.items.clone()).collect();
                self.name(class);
            }
        }
        // "Byte(x)" and "Character.from(65)"
        let target = match e {
            Expr::Call(callee, _) => Some(&mut **callee),
            Expr::Field(object, _) => Some(&mut **object),
            _ => None,
        };
        if let Some(Expr::Name(name)) = target {
            self.name(name);
        }
    }
}

// "type A = B; type B = Array of Int;" ends with A being the array
// Aliases that speak of aliases are followed to the end
fn aliases(program: &Program, more: bool) -> Result<HashMap<String, Type>, (usize, String)> {
    let taken: HashSet<&str> = program.classes.iter().map(|c| c.name.as_str())
        .chain(program.interfaces.iter().map(|i| i.name.as_str()))
        .chain(program.enums.iter().map(|e| e.name.as_str()))
        .collect();
    let mut found = HashMap::new();
    for (name, ty, line) in &program.aliases {
        if taken.contains(name.as_str()) || found.insert(name.clone(), ty.clone()).is_some() {
            return Err((*line, format!("the name '{name}' is taken")));
        }
    }
    let mut full = HashMap::new();
    for (name, ty, line) in &program.aliases {
        // "more" so that "type A = Array of Short" means what it says
        let mut v = Rename { own: HashSet::new(), aliases: found.clone(), more };
        let mut meant = ty.clone();
        // Twenty steps of following; still an alias after that means a circle
        for _ in 0..20 {
            visit::ty(&mut v, &mut meant);
        }
        if speaks_of(&meant, &found) {
            return Err((*line, format!("'type {name}' stands for itself")));
        }
        full.insert(name.clone(), meant);
    }
    Ok(full)
}

fn speaks_of(t: &Type, names: &HashMap<String, Type>) -> bool {
    names.contains_key(&t.name)
        || t.of.as_ref().map_or(false, |of| speaks_of(of, names))
        || t.items.iter().any(|i| speaks_of(i, names))
}

// "own" collects the program's names (and generic names such as T), which are never replaced
pub fn rename(program: &mut Program, more: bool) -> Result<(), (usize, String)> {
    let mut own: HashSet<String> = program.classes.iter()
        .flat_map(|c| std::iter::once(&c.name).chain(&c.generics))
        .chain(program.interfaces.iter().map(|i| &i.name))
        .chain(program.enums.iter().map(|e| &e.name))
        .cloned()
        .collect();
    for f in &program.functions {
        own.insert(f.name.clone());
        own.extend(f.generics.iter().cloned());
    }
    let mut v = Rename { own, aliases: aliases(program, more)?, more };
    program.classes.iter_mut().for_each(|c| visit::class(&mut v, c));
    program.functions.iter_mut().chain(&mut program.tests)
        .for_each(|f| visit::function(&mut v, f));
    for i in &mut program.interfaces {
        i.methods.iter_mut().for_each(|f| visit::function(&mut v, f));
    }
    program.consts.iter_mut().for_each(|c| visit::field(&mut v, c));
    visit::block(&mut v, &mut program.statements);
    for extension in &mut program.extensions {
        visit::ty(&mut v, &mut extension.target);
        for m in &mut extension.methods {
            visit::function(&mut v, &mut m.function);
        }
    }
    Ok(())
}
