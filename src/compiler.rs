// Lays out the program's functions for the VM. Their code is written by the
// path through NIR: nir::lower, nir::verify, then nir::bytegen.
use crate::ast::*;
use crate::bytecode::{Bytecode, FunctionCode};
use crate::checker::{Narrows, Owners};
use crate::classes::{self, Classes};
use crate::nir::lower::Root;
use std::collections::HashMap;

// What the VM needs to run one class
struct ClassCode {
    vtable: Vec<usize>, // Slot -> function index
    invariant: Option<usize>,
}

struct Globals<'a> {
    classes: Classes<'a>,
    code: HashMap<&'a str, ClassCode>,
    sets: std::cell::RefCell<Vec<String>>, // Type names used by "is"
    names: Vec<&'a str>, // Method names used by interfaces
}

impl Globals<'_> {
    // "x is T" becomes a test against a numbered set of classes
    fn set_of(&self, name: &str) -> usize {
        let mut sets = self.sets.borrow_mut();
        sets.iter().position(|n| n == name).unwrap_or_else(|| {
            sets.push(name.to_string());
            sets.len() - 1
        })
    }

    // Is this class, one of its parents, or an interface of it called "name"?
    fn is_a(&self, class: &str, name: &str) -> bool {
        let mut current = Some(class);
        while let Some(class) = current {
            let Some(info) = self.classes.get(class) else {
                break;
            };
            if class == name || info.interfaces.iter().any(|i| *i == name) {
                return true;
            }
            current = info.def.parent.as_deref();
        }
        false
    }
}

// The VM path: check, give every function a number, lower to NIR, then turn NIR
// into bytecode. A Call instruction holds only the number, so numbers come first
pub fn compile(program: &Program) -> Result<Bytecode, String> {
    // Type errors stop here, before any code runs
    let (program, owners, narrows) = crate::templates::prepare(program)?;
    let program = &*program;

    // Give every function, constructor and method its index
    let classes = classes::build(program)?;
    let mut next = program.functions.len();
    let mut methods: HashMap<(&str, &str), usize> = HashMap::new();
    for def in &program.classes {
        methods.insert((def.name.as_str(), def.name.as_str()), next); // The constructor
        next += 1;
        for m in def.methods.iter().filter(|m| m.function.name != def.name) {
            methods.insert((def.name.as_str(), m.function.name.as_str()), next);
            next += 1;
        }
        if !classes[def.name.as_str()].invariants.is_empty() {
            next += 1; // The function that checks the invariants
        }
    }
    let mut code = HashMap::new();
    for def in &program.classes {
        let vtable = classes[def.name.as_str()].vtable.iter()
            .map(|s| methods[&(s.owner.name.as_str(), s.method.function.name.as_str())])
            .collect();
        let constructor = methods[&(def.name.as_str(), def.name.as_str())];
        let count = def.methods.iter().filter(|m| m.function.name != def.name).count();
        let has = !classes[def.name.as_str()].invariants.is_empty();
        let invariant = has.then(|| constructor + count + 1);
        code.insert(def.name.as_str(), ClassCode { vtable, invariant });
    }
    let mut names: Vec<&str> = Vec::new();
    for i in &program.interfaces {
        for m in &i.methods {
            if !names.contains(&m.name.as_str()) {
                names.push(&m.name);
            }
        }
    }
    let globals = Globals { classes, code, names, sets: Default::default() };

    // The order of this list must match the numbering above and in script_index
    // The functions, in the order of their indexes. Their code comes later
    let slot = |name: String, arity: usize, is_method: bool| {
        FunctionCode { name, arity, is_method, chunk: Default::default() }
    };
    let mut functions = Vec::new();
    for f in &program.functions {
        functions.push(slot(f.name.clone(), f.params.len(), false));
    }
    for def in &program.classes {
        let info = &globals.classes[def.name.as_str()];
        let count = info.constructor().map_or(0, |m| m.function.params.len());
        functions.push(slot(def.name.clone(), count + 1, true));
        for m in def.methods.iter().filter(|m| m.function.name != def.name) {
            let name = format!("{}.{}", def.name, m.function.name);
            functions.push(slot(name, m.function.params.len() + 1, true));
        }
        if !info.invariants.is_empty() {
            functions.push(slot(def.name.clone(), 1, true));
        }
    }
    let mut statics = Vec::new(); // Name, and where the script sets it
    for def in &program.classes {
        for m in &def.static_methods {
            let f = &m.function;
            functions.push(slot(f.name.clone(), f.params.len(), false));
        }
        for field in def.statics.iter().filter(|f| f.default.is_some()) {
            statics.push((format!("{}.{}", def.name, field.name), 0, 0));
        }
    }
    for extension in &program.extensions {
        let kind = match extension.target.name.as_str() {
            kind @ ("String" | "List" | "Char" | "Float" | "Decimal" | "Map") => kind,
            _ => "Array",
        };
        for m in &extension.methods {
            let name = format!("{kind}.{}", m.function.name);
            functions.push(slot(name, m.function.params.len() + 1, false));
        }
    }
    // Top-level statements run first, then main (if there is one)
    let entry = functions.len();
    debug_assert_eq!(entry, script_index(program)?);
    // "@script" is no name a program can write: a function of the program called
    // "script" is another one, and shows in stack traces
    functions.push(slot("@script".into(), 0, false));
    let mut callables: Vec<(usize, String)> = program.functions.iter().enumerate()
        .map(|(index, f)| (index, f.name.clone()))
        .collect();
    let mut tests = Vec::new();
    let mut roots = vec![(entry, Root::Script)];
    for test in &program.tests {
        let body = functions.len();
        functions.push(slot(format!("test \"{}\"", test.name), 0, false));
        roots.push((body, Root::Test(tests.len())));
        roots.push((functions.len(), Root::Start(body)));
        tests.push((test.name.clone(), functions.len()));
        functions.push(slot("@script".into(), 0, false));
    }
    // Lambdas and generic copies are found while lowering, so they get the numbers after the rest
    let base = functions.len();
    let (module, extras) = checked_nir(program, &owners, &narrows, base, &roots)?;
    // Function values and the copies of generic functions, which are new here
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for (place, extra) in extras.iter().enumerate() {
        if extra.lambda {
            let number = seen.entry(&extra.key).or_default();
            *number += 1;
            callables.push((base + place, format!("{}#{number}", extra.key)));
        }
        let arity = module.functions[base + place].params.len();
        functions.push(slot(extra.name.clone(), arity, false));
    }
    let marks = write_code(&globals, program, &module, &mut functions, entry)?;
    let count = statics.len();
    for (place, (_, from, to)) in statics.iter_mut().enumerate() {
        (*from, *to) = (marks[place], marks[place + 1]);
    }
    let statements = marks[count..].to_vec();
    let field_counts = program.classes.iter()
        .map(|c| globals.classes[c.name.as_str()].fields.len())
        .collect();
    let vtables = program.classes.iter()
        .map(|c| globals.code[c.name.as_str()].vtable.clone())
        .collect();
    let named: Vec<HashMap<usize, usize>> = program.classes.iter()
        .map(|c| {
            let info = &globals.classes[c.name.as_str()];
            let table = &globals.code[c.name.as_str()].vtable;
            globals.names.iter().enumerate()
                .filter_map(|(id, name)| info.slot(name).map(|(slot, _)| (id, table[slot])))
                .collect()
        })
        .collect();
    let invariants = program.classes.iter()
        .map(|c| globals.code[c.name.as_str()].invariant)
        .collect();
    let class_sets = globals.sets.borrow().iter()
        .map(|name| program.classes.iter().map(|c| globals.is_a(&c.name, name)).collect())
        .collect();
    let shapes = program.classes.iter()
        .map(|c| crate::heap::Shape {
            name: c.name.clone(),
            fields: globals.classes[c.name.as_str()].fields.iter()
                .map(|(f, _)| f.name.clone())
                .collect(),
            record: c.record,
        })
        .collect();
    Ok(Bytecode { statements, statics, callables, tests, shapes, functions, field_counts, vtables, named, invariants, entry, class_sets })
}

// The "nawa build" path stops at NIR; src/llvm continues from there
/// The NIR of a whole program for "nawa build", and where its script is
pub fn nir_program(program: &Program) -> Result<(crate::nir::Module, usize), String> {
    let (program, owners, narrows) = crate::templates::prepare(program)?;
    let program = &*program;
    let entry = script_index(program)?;
    let roots = [(entry, Root::Script)];
    let (mut module, _) = checked_nir(program, &owners, &narrows, entry + 1, &roots)?;
    // Error reports name functions as the VM does: a generic one without the
    // types of this copy, a static method without its class
    for f in &mut module.functions {
        if let Some(at) = f.name.find('<') {
            f.name.truncate(at);
        }
    }
    for class in &program.classes {
        let checks = format!("{}.invariant", class.name);
        for f in module.functions.iter_mut().filter(|f| f.name == checks) {
            f.name = class.name.clone();
        }
        for m in &class.static_methods {
            let full = format!("{}.{}", class.name, m.function.name);
            for f in module.functions.iter_mut().filter(|f| f.name == full) {
                f.name = m.function.name.clone();
            }
        }
    }
    Ok((module, entry))
}

// The same counting as in compile()
// The script comes after every function, method and extension
fn script_index(program: &Program) -> Result<usize, String> {
    let classes = classes::build(program)?;
    let mut count = program.functions.len();
    for def in &program.classes {
        count += 1; // The constructor
        count += def.methods.iter().filter(|m| m.function.name != def.name).count();
        count += usize::from(!classes[def.name.as_str()].invariants.is_empty());
        count += def.static_methods.len();
    }
    Ok(count + program.extensions.iter().map(|x| x.methods.len()).sum::<usize>())
}

/// The NIR of the program's own functions, as "nawa ir" shows it
pub fn nir_text(program: &Program) -> Result<String, String> {
    let (program, owners, narrows) = crate::templates::prepare(program)?;
    let program = &*program;
    let (module, _) = checked_nir(program, &owners, &narrows, 0, &[])?;
    Ok(crate::nir::print::module(&module))
}

// "external" means NIR has only the signature; only natives and unused generics may be that
// Gives the code of every function, and where the script's marks are
fn write_code(
    globals: &Globals,
    program: &Program,
    module: &crate::nir::Module,
    functions: &mut [FunctionCode],
    entry: usize,
) -> Result<Vec<usize>, String> {
    let tables = crate::nir::bytegen::Tables {
        classes: &module.classes,
        set: &|name| globals.set_of(name),
        method: &|name| globals.names.iter().position(|n| *n == name),
    };
    let mut found = Vec::new();
    for (index, f) in module.functions.iter().enumerate() {
        if !f.external {
            let (chunk, marks) = crate::nir::bytegen::chunk(f, &tables)?;
            functions[index].chunk = chunk;
            if index == entry {
                found = marks;
            }
            continue;
        }
        // These are never called: natives, and generics as they are written
        let unused = f.name == "?"
            || program.functions.get(index).map_or(false, |g| g.native || !g.generics.is_empty())
            || program.classes.iter().any(|c| {
                c.static_methods.iter().chain(&c.methods).any(|m| {
                    (m.function.native || !m.function.generics.is_empty())
                        && f.name == format!("{}.{}", c.name, m.function.name)
                })
            });
        if !unused {
            return Err(format!("internal error: '{}' was not lowered", f.name));
        }
    }
    Ok(found)
}

// verify() checks the NIR itself, so a mistake in lowering shows up here and not as a crash later
fn checked_nir(
    program: &Program,
    owners: &Owners,
    narrows: &Narrows,
    base: usize,
    roots: &[(usize, Root)],
) -> Result<(crate::nir::Module, Vec<crate::nir::lower::Extra>), String> {
    let (module, extras) = crate::nir::lower::program(program, owners, narrows, base, roots)?;
    crate::nir::verify::module(&module).map_err(|e| format!("internal error: bad NIR {e}"))?;
    Ok((module, extras))
}

// "old(x)" in an "ensures" means the value x had on entry
// Finds every old(...) so its value can be saved on entry
pub fn collect_old<'e>(e: &'e Expr, found: &mut Vec<&'e Expr>) {
    match e {
        Expr::Old(inner) => found.push(&**inner),
        Expr::Try(a) | Expr::Unary(_, a) | Expr::Field(a, _) | Expr::Is(a, _) => collect_old(a, found),
        Expr::Range(a, b, step, _) => [a, b].into_iter().chain(step)
            .for_each(|e| collect_old(e, found)),
        Expr::Slice(a, b, c, _) => [a, b, c].into_iter().for_each(|e| collect_old(e, found)),
        Expr::Binary(a, _, b) | Expr::Index(a, b) | Expr::Coalesce(a, b) | Expr::Safe(a, b) => {
            collect_old(a, found);
            collect_old(b, found);
        }
        Expr::Call(callee, args) => {
            collect_old(callee, found);
            args.iter().for_each(|a| collect_old(&a.value, found));
        }
        Expr::New { args, .. } => args.iter().for_each(|a| collect_old(&a.value, found)),
        Expr::Match { subject, arms, otherwise } => {
            collect_old(subject, found);
            arms.iter().for_each(|arm| {
                collect_old(&arm.value, found);
                if let Some(guard) = &arm.guard {
                    collect_old(guard, found);
                }
            });
            if let Some(value) = otherwise {
                collect_old(value, found);
            }
        }
        Expr::Map(pairs) => pairs.iter().for_each(|(k, v)| {
            collect_old(k, found);
            collect_old(v, found);
        }),
        Expr::Interpolation(items) | Expr::Array(items) | Expr::Tuple(items) => items.iter().for_each(|i| collect_old(i, found)),
        _ => {}
    }
}
