// classes.rs: works out what each class really contains once inheritance is applied.
//
// Fields: the parent's come first, so code written for the parent finds them at the
// same numbers in a child. Virtual table: each method has a slot number; an
// override replaces the entry and keeps the number, so a call "slot 2" runs the
// child's code on a child object.

// Class layout: inherited fields and methods, and the override rules.
// The checker and the compiler both use it.
use crate::ast::*;
use std::collections::HashMap;

// One entry of the virtual table
#[derive(Clone, Copy)]
pub struct Slot<'a> {
    pub owner: &'a Class,   // Class of the code that runs
    pub method: &'a Method, // The code that runs
    pub root: &'a Method,   // First declaration: defaults and contracts
}

// Everything about one class
pub struct Info<'a> {
    pub def: &'a Class,
    pub index: usize,
    pub fields: Vec<(&'a Field, &'a Class)>, // Parent fields come first
    pub vtable: Vec<Slot<'a>>,               // Parent methods keep their place
    pub invariants: Vec<&'a Contract>,       // Parent invariants come first
    pub interfaces: Vec<&'a str>,            // Including the parent's
}

impl<'a> Info<'a> {
    pub fn field(&self, name: &str) -> Option<(usize, &'a Field, &'a Class)> {
        let index = self.fields.iter().position(|(f, _)| f.name == name)?;
        let (field, owner) = self.fields[index];
        Some((index, field, owner))
    }

    pub fn slot(&self, name: &str) -> Option<(usize, Slot<'a>)> {
        let index = self.vtable.iter().position(|s| s.method.function.name == name)?;
        Some((index, self.vtable[index]))
    }

    pub fn constructor(&self) -> Option<&'a Method> {
        let def = self.def;
        def.methods.iter().find(|m| m.function.name == def.name)
    }
}

pub type Classes<'a> = HashMap<&'a str, Info<'a>>;

// Parents are built before children, whatever the order in the file
pub fn build(program: &Program) -> Result<Classes<'_>, String> {
    let mut classes = Classes::new();
    for class in &program.classes {
        add(program, &class.name, &mut classes, &mut Vec::new())?;
    }
    Ok(classes)
}

// "chain" is the path being built, to detect a class that inherits from itself
fn add<'a>(
    program: &'a Program,
    name: &str,
    classes: &mut Classes<'a>,
    chain: &mut Vec<&'a str>,
) -> Result<(), String> {
    if classes.contains_key(name) {
        return Ok(());
    }
    let (index, def) = program.classes.iter().enumerate()
        .find(|(_, c)| c.name == name)
        .ok_or_else(|| format!("unknown class '{name}'"))?;
    let fail = |message: String| Err(format!("line {}: {message}", def.line));
    if chain.contains(&def.name.as_str()) {
        return fail(format!("'{name}' inherits from itself"));
    }
    chain.push(&def.name);

    let mut fields = Vec::new();
    let mut vtable: Vec<Slot<'a>> = Vec::new();
    let mut invariants: Vec<&'a Contract> = Vec::new();
    let mut interfaces: Vec<&'a str> = Vec::new();
    if let Some(parent) = &def.parent {
        add(program, parent, classes, chain)?;
        let info = &classes[parent.as_str()];
        // Only its own cases are children of an enum
        if !info.def.cases.is_empty() && !info.def.cases.contains(&def.name) {
            return fail(format!("'{parent}' is an enum: add a case to it instead"));
        }
        if !info.def.open {
            return fail(format!("'{parent}' is not 'open', so it cannot be inherited"));
        }
        fields = info.fields.clone();
        vtable = info.vtable.clone();
        invariants = info.invariants.clone();
        interfaces = info.interfaces.clone();
    }

    // Own fields after the inherited ones
    for field in &def.fields {
        let taken = fields.iter().any(|(f, _): &(&Field, &Class)| f.name == field.name)
            || vtable.iter().any(|s| s.method.function.name == field.name);
        if taken {
            return fail(format!("'{}' already exists in a parent class", field.name));
        }
        fields.push((field, def));
    }

    for method in &def.methods {
        let f = &method.function;
        if f.name == def.name {
            if method.open || method.overrides {
                return fail("a constructor cannot be 'open' or 'override'".into());
            }
            continue;
        }
        if method.abstract_ && !def.abstract_ {
            return fail(format!("only an 'abstract class' has an abstract method like '{}'", f.name));
        }
        if method.open && !method.public && !def.protected.contains(&f.name) {
            return fail(format!("private method '{}' cannot be 'open'", f.name));
        }
        if fields.iter().any(|(field, _)| field.name == f.name) {
            return fail(format!("'{}' is already a field", f.name));
        }
        // Same name as a parent method: an override, which must repeat the signature. New name: a new slot
        match vtable.iter().position(|s| s.method.function.name == f.name) {
            Some(i) => {
                let parent = vtable[i];
                if !method.overrides {
                    return fail(format!("'{}' exists in a parent: write 'override'", f.name));
                }
                if !(parent.method.open || parent.method.overrides) {
                    return fail(format!("'{}' is not 'open' in the parent", f.name));
                }
                let base = &parent.root.function;
                let guarded = def.protected.contains(&f.name);
                let same_signature = method.public == parent.method.public
                    && guarded == parent.owner.protected.contains(&f.name)
                    && f.returns == base.returns
                    && f.params.len() == base.params.len()
                    && f.params.iter().zip(&base.params)
                        .all(|(a, b)| a.name == b.name && a.ty == b.ty);
                if !same_signature {
                    return fail(format!("'{}' does not match the parent's signature", f.name));
                }
                if !f.contracts.is_empty() || f.params.iter().any(|p| p.default.is_some()) {
                    return fail(format!(
                        "'{}' inherits contracts and defaults and cannot add its own",
                        f.name
                    ));
                }
                vtable[i] = Slot { owner: def, method, root: parent.root };
            }
            None if method.overrides => {
                return fail(format!("'{}' has nothing to override", f.name));
            }
            None => vtable.push(Slot { owner: def, method, root: method }),
        }
    }
    if let Some(slot) = vtable.iter().find(|s| s.method.abstract_ && !def.abstract_) {
        return fail(format!(
            "'{name}' needs 'override function {}', or be 'abstract' itself",
            slot.method.function.name
        ));
    }
    // Every interface method needs a public method with the same signature
    for wanted in &def.implements {
        let Some(interface) = program.interfaces.iter().find(|i| i.name == *wanted) else {
            return fail(format!("unknown interface '{wanted}'"));
        };
        for signature in &interface.methods {
            let found = vtable.iter().find(|s| s.method.function.name == signature.name);
            let matches = found.map_or(false, |s| {
                let f = &s.root.function;
                s.method.public
                    && f.generics.is_empty()
                    && f.returns == signature.returns
                    && f.params.len() == signature.params.len()
                    && f.params.iter().zip(&signature.params)
                        .all(|(a, b)| a.name == b.name && a.ty == b.ty)
            });
            if !matches {
                return fail(format!(
                    "'{name}' needs a public '{}' that matches '{wanted}'",
                    signature.name
                ));
            }
        }
        interfaces.push(&interface.name);
    }
    invariants.extend(def.invariants.iter());

    chain.pop();
    classes.insert(&def.name, Info { def, index, fields, vtable, invariants, interfaces });
    Ok(())
}
