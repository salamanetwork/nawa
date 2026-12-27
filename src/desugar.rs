// What the rest of the compiler does not need to know about:
// - an interface that inherits others is given all their methods
// - a method with a body in an interface becomes a function that takes "self",
//   and each class that has no method of its own gets one that calls it
// - the contracts of an interface method go to the method that implements it
use crate::ast::*;
use crate::visit::{self, Visit};
use std::collections::{HashMap, HashSet};

type Failed = (usize, String);

// One method a class owes because it implements an interface
#[derive(Clone)]
struct Wanted {
    signature: Function, // Without a body
    contracts: Vec<Contract>,
    default: Option<String>, // The interface whose body it is
}

struct SelfName;

// A default method body moves into a plain function, where "self" is just its
// first parameter
impl Visit for SelfName {
    fn expr(&mut self, e: &mut Expr) {
        if *e == Expr::SelfRef {
            *e = Expr::Name("self".into());
        }
    }
}

fn named(name: &str) -> Type {
    Type { name: name.into(), of: None, nullable: false, items: Vec::new() }
}

// Finds calls of "params" functions and packs the extra arguments into an array
// "sum(1, 2, 3)" of a function with "params" is "sum([1, 2, 3])"
struct Rest {
    names: HashMap<String, usize>, // Name and how many come before
    library: bool,                 // The library means its own names
}

impl Visit for Rest {
    fn line(&mut self, line: usize) {
        self.library = line / crate::loader::STRIDE >= crate::loader::LIBRARY;
    }

    fn expr(&mut self, e: &mut Expr) {
        // The library is left alone: a program's "params" function may share a name with one of its calls
        if self.library {
            return;
        }
        let Expr::Call(callee, args) = e else { return };
        let Expr::Name(name) = &**callee else { return };
        let Some(&before) = self.names.get(name) else { return };
        if args.iter().any(|a| a.name.is_some()) || args.len() < before {
            return;
        }
        let rest = args.split_off(before).into_iter().map(|a| a.value).collect();
        args.push(Arg { name: None, value: crate::parser::joined(rest) });
    }
}

// Only top-level functions may have "params": a method call is found by the type
// of the object, which is not known yet
fn gather(program: &mut Program) -> Result<(), Failed> {
    let methods = program.classes.iter()
        .flat_map(|c| c.methods.iter().chain(&c.static_methods))
        .map(|m| &m.function)
        .chain(program.extensions.iter().flat_map(|x| &x.methods).map(|m| &m.function))
        .chain(program.interfaces.iter().flat_map(|i| &i.methods));
    for f in methods {
        if f.params.iter().any(|p| p.rest) {
            return Err((f.line, "'params' is for functions outside a class".into()));
        }
    }
    let rest: HashMap<String, usize> = program.functions.iter()
        .filter(|f| f.params.last().map_or(false, |p| p.rest))
        .map(|f| (f.name.clone(), f.params.len() - 1))
        .collect();
    if rest.is_empty() {
        return Ok(());
    }
    let mut v = Rest { names: rest, library: false };
    program.classes.iter_mut().for_each(|c| visit::class(&mut v, c));
    program.functions.iter_mut().chain(&mut program.tests)
        .for_each(|f| visit::function(&mut v, f));
    for i in &mut program.interfaces {
        i.methods.iter_mut().for_each(|f| visit::function(&mut v, f));
    }
    program.consts.iter_mut().for_each(|c| visit::field(&mut v, c));
    visit::block(&mut v, &mut program.statements);
    for extension in &mut program.extensions {
        for m in &mut extension.methods {
            visit::function(&mut v, &mut m.function);
        }
    }
    Ok(())
}

// Removes what later passes should not have to know. In order:
//   serial.rs   writes the JSON functions that a program asks for
//   gather      "params"
//   boxing.rs   variables that a lambda changes become shared boxes
//   templates   functions copied per type are set aside for templates.rs
//   interfaces  inheritance, default methods and contracts
pub fn desugar(program: &mut Program) -> Result<(), Failed> {
    crate::serial::write(program)?;
    gather(program)?;
    program.functions.iter_mut().chain(&mut program.tests).for_each(crate::boxing::function);
    let members = program.classes.iter_mut()
        .flat_map(|c| c.methods.iter_mut().chain(&mut c.static_methods))
        .map(|m| &mut m.function)
        .chain(program.extensions.iter_mut().flat_map(|x| &mut x.methods).map(|m| &mut m.function));
    members.for_each(crate::boxing::function);
    // A function with constraints or untyped parameters cannot be checked once for
    // all types, so it leaves the list; the checker copies it for each call
    // What is copied for each call is set aside
    let (templates, plain) = std::mem::take(&mut program.functions).into_iter()
        .partition(|f: &Function| !f.bounds.is_empty() || f.params.iter().any(|p| p.ty.name.is_empty()));
    program.templates = templates;
    program.functions = plain;
    // Each interface is worked out once: its ancestors and all its methods
    let mut done: HashMap<String, (Vec<String>, Vec<Wanted>)> = HashMap::new();
    for i in 0..program.interfaces.len() {
        let name = program.interfaces[i].name.clone();
        inherit(program, &name, &mut done, &mut Vec::new())?;
    }
    // The bodies, each as a function of its own
    for interface in &program.interfaces {
        // "Interface.method" is a name with a dot, so no user function can collide with it
        for (number, method) in interface.methods.iter().enumerate() {
            if !interface.bodies[number] {
                continue;
            }
            let mut function = method.clone();
            function.name = format!("{}.{}", interface.name, method.name);
            function.contracts = Vec::new();
            function.params.insert(0, Param {
                name: "self".into(), ty: named(&interface.name), default: None, rest: false,
            });
            visit::block(&mut SelfName, &mut function.body);
            program.functions.push(function);
        }
    }
    for interface in &mut program.interfaces {
        let (ancestors, methods) = done.remove(&interface.name).unwrap_or_default();
        interface.parents = ancestors;
        interface.bodies = methods.iter().map(|m| m.default.is_some()).collect();
        interface.methods = methods.iter()
            .map(|m| Function { contracts: m.contracts.clone(), ..m.signature.clone() })
            .collect();
    }
    implement(program)
}

// "chain" is the path walked so far, to catch a circle of "inherits"
// All that "name" asks for, its own declarations before what it inherits
fn inherit(
    program: &Program,
    name: &str,
    done: &mut HashMap<String, (Vec<String>, Vec<Wanted>)>,
    chain: &mut Vec<String>,
) -> Result<(), Failed> {
    if done.contains_key(name) {
        return Ok(());
    }
    let Some(interface) = program.interfaces.iter().find(|i| i.name == name) else {
        return Ok(()); // Reported by whoever names it
    };
    let line = interface.line;
    if chain.iter().any(|c| c == name) {
        return Err((line, format!("'{name}' inherits from itself")));
    }
    chain.push(name.to_string());
    let mut ancestors: Vec<String> = Vec::new();
    let mut methods: Vec<Wanted> = Vec::new();
    let mut own = HashSet::new();
    for (number, method) in interface.methods.iter().enumerate() {
        if !own.insert(method.name.clone()) {
            return Err((method.line, format!("'{}' is declared twice", method.name)));
        }
        let mut signature = method.clone();
        signature.body = Vec::new();
        signature.contracts = Vec::new();
        methods.push(Wanted {
            signature,
            contracts: method.contracts.clone(),
            default: interface.bodies[number].then(|| name.to_string()),
        });
    }
    for parent in &interface.parents {
        if !program.interfaces.iter().any(|i| i.name == *parent) {
            return Err((line, format!("unknown interface '{parent}'")));
        }
        inherit(program, parent, done, chain)?;
        let (above, inherited) = &done[parent];
        for a in std::iter::once(parent).chain(above) {
            if !ancestors.contains(a) {
                ancestors.push(a.clone());
            }
        }
        for wanted in inherited {
            let method = &wanted.signature.name;
            let Some(mine) = methods.iter_mut().find(|m| m.signature.name == *method) else {
                methods.push(wanted.clone());
                continue;
            };
            if !same(&mine.signature, &wanted.signature) {
                return Err((line, format!("'{name}' gets two different '{method}'")));
            }
            // What a parent promised still holds
            for c in &wanted.contracts {
                if !mine.contracts.iter().any(|have| have.line == c.line) {
                    mine.contracts.push(c.clone());
                }
            }
            if !own.contains(method) && mine.default != wanted.default {
                match (&mine.default, &wanted.default) {
                    (None, Some(_)) => mine.default = wanted.default.clone(),
                    (Some(a), Some(b)) => {
                        return Err((line, format!(
                            "'{name}' gets '{method}' from '{a}' and from '{b}': declare it in '{name}'"
                        )));
                    }
                    _ => {}
                }
            }
        }
    }
    chain.pop();
    done.insert(name.to_string(), (ancestors, methods));
    Ok(())
}

// Two parents may ask for one method only if the whole signature agrees
fn same(a: &Function, b: &Function) -> bool {
    a.returns == b.returns
        && a.params.len() == b.params.len()
        && a.params.iter().zip(&b.params).all(|(a, b)| a.name == b.name && a.ty == b.ty)
}

// For each class: add the ancestors to "implements", add a forwarding method
// where the body comes from an interface, and attach inherited contracts
// Gives each class its interfaces' ancestors, default methods and contracts
fn implement(program: &mut Program) -> Result<(), Failed> {
    let interfaces: HashMap<String, (Vec<String>, Vec<Function>, Vec<bool>)> = program.interfaces
        .iter()
        .map(|i| (i.name.clone(), (i.parents.clone(), i.methods.clone(), i.bodies.clone())))
        .collect();
    // Sorted by depth in the class tree, so a parent is finished before its child
    // Parents first: what a class inherits is already in them
    let mut order: Vec<usize> = (0..program.classes.len()).collect();
    let depth = |classes: &[Class], at: usize| {
        let mut current = &classes[at];
        let mut steps = 0;
        while let Some(parent) = current.parent.as_ref()
            .and_then(|p| classes.iter().find(|c| c.name == *p))
        {
            steps += 1;
            if steps > classes.len() {
                break; // A circle, reported later
            }
            current = parent;
        }
        steps
    };
    order.sort_by_key(|&at| depth(&program.classes, at));
    for at in order {
        let mut all: Vec<String> = Vec::new();
        for name in &program.classes[at].implements {
            let above = interfaces.get(name).map(|i| i.0.clone()).unwrap_or_default();
            for a in std::iter::once(name.clone()).chain(above) {
                if !all.contains(&a) {
                    all.push(a);
                }
            }
        }
        program.classes[at].implements = all.clone();
        // To report two interfaces that each give a body for the same method
        let mut given: HashMap<String, String> = HashMap::new(); // Method: from which body
        for name in &all {
            let Some((_, methods, bodies)) = interfaces.get(name) else { continue };
            for (number, wanted) in methods.iter().enumerate() {
                let method = &wanted.name;
                let own = program.classes[at].methods.iter()
                    .position(|m| m.function.name == *method);
                // What the nearest parent with this method implements
                let inherited = above(&program.classes, at, method).map(|p| p.implements.clone());
                match own {
                    Some(found) => {
                        let line = program.classes[at].line;
                        let class = &mut program.classes[at];
                        let m = &mut class.methods[found];
                        if let Some(other) = given.get(method) {
                            let body = format!("{}.{method}", bodies_of(name, number, &interfaces));
                            if bodies[number] && *other != body {
                                return Err((line, format!(
                                    "'{}' gets '{method}' from two interfaces: write it",
                                    class.name
                                )));
                            }
                        }
                        if wanted.contracts.is_empty() {
                            continue;
                        }
                        // The parent already checks these contracts, and an override keeps them;
                        // adding them again would check them twice
                        if m.overrides {
                            if !inherited.map_or(false, |p| p.contains(name)) {
                                return Err((m.function.line, format!(
                                    "'{method}' of the parent does not have the contracts of '{name}': \
                                     write 'implements {name}' on the parent"
                                )));
                            }
                        } else {
                            for c in &wanted.contracts {
                                m.function.contracts.push(c.clone());
                            }
                        }
                    }
                    None => match inherited {
                        Some(parent) => {
                            if !wanted.contracts.is_empty() && !parent.contains(name) {
                                return Err((program.classes[at].line, format!(
                                    "'{method}' of the parent does not have the contracts of '{name}': \
                                     write 'implements {name}' on the parent"
                                )));
                            }
                        }
                        None if bodies[number] => {
                            let line = program.classes[at].line;
                            let source = format!("{}.{method}", bodies_of(name, number, &interfaces));
                            given.insert(method.clone(), source.clone());
                            let made = forwarder(wanted, &source, line);
                            program.classes[at].methods.push(made);
                        }
                        None => {} // Reported as missing
                    },
                }
            }
        }
    }
    Ok(())
}

// Finds which interface really wrote a body that was copied down
// The interface that wrote the body "name" has for its method "number"
fn bodies_of(
    name: &str,
    number: usize,
    interfaces: &HashMap<String, (Vec<String>, Vec<Function>, Vec<bool>)>,
) -> String {
    let (parents, methods, _) = &interfaces[name];
    let method = &methods[number];
    // It was copied with its line, so the one that declares it there wrote it
    parents.iter().rev()
        .find(|p| interfaces.get(*p).map_or(false, |(_, theirs, bodies)| {
            theirs.iter().zip(bodies)
                .any(|(m, body)| *body && m.name == method.name && m.line == method.line)
        }))
        .map_or_else(|| name.to_string(), String::clone)
}

// The nearest parent class that has a method of this name
fn above<'a>(classes: &'a [Class], at: usize, method: &str) -> Option<&'a Class> {
    let mut current = &classes[at];
    for _ in 0..classes.len() {
        current = classes.iter().find(|c| Some(&c.name) == current.parent.as_ref())?;
        if current.methods.iter().any(|m| m.function.name == method) {
            return Some(current);
        }
    }
    None
}

// The class gets "function f(a) return Interface.f(self, a); end"
fn forwarder(wanted: &Function, source: &str, line: usize) -> Method {
    let args = std::iter::once(Expr::SelfRef)
        .chain(wanted.params.iter().map(|p| Expr::Name(p.name.clone())))
        .map(|value| Arg { name: None, value })
        .collect();
    let call = Expr::Call(Box::new(Expr::Name(source.to_string())), args);
    let kind = if wanted.returns.name == "Void" {
        StmtKind::Expr(call)
    } else {
        StmtKind::Return(Some(call))
    };
    let mut function = wanted.clone();
    function.line = line;
    function.body = vec![Stmt { line, kind }];
    Method { function, public: true, open: true, overrides: false, abstract_: false }
}
