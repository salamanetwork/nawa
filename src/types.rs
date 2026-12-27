// The other names of types. "Integer" becomes "Int", and a sized type gets a
// name no program can write ("#Byte"), so later steps need not know whether
// it was asked for.
use crate::ast::*;
use crate::limits::Limit;
use crate::visit::{self, Visit};
use std::collections::HashSet;

// Always there
const CORE: [(&str, &str); 5] = [
    ("Integer", "Int"),
    ("Double", "Float"),
    ("Boolean", "Bool"),
    ("Character", "Char"),
    ("Byte", "#Byte"),
];

// Behind "import Nawa.Types.*;"
const MORE: [(&str, &str); 20] = [
    ("Bit", "#Bit"),
    ("Short", "#Short"),
    ("Word", "#Word"),
    ("Real", "Float"),
    ("Long", "Int"),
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

struct Rename {
    own: HashSet<String>, // The program's names win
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

impl Visit for Rename {
    fn ty(&mut self, t: &mut Type) {
        self.name(&mut t.name);
    }

    fn expr(&mut self, e: &mut Expr) {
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

pub fn rename(program: &mut Program, more: bool) {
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
    let mut v = Rename { own, more };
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
}
