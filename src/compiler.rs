use crate::ast::*;
use crate::builtins::Builtin;
use crate::bytecode::{Bytecode, Chunk, FunctionCode, Op, TypeTest, Value};
use crate::checker::{check, order_args, Narrows, Owners};
use crate::decimal::Decimal;
use crate::classes::{self, Classes, Info};
use crate::nir::lower::Root;
use std::collections::HashMap;

type Compiled = Result<(), String>;
type Signatures<'a> = HashMap<&'a str, (usize, &'a Function)>;

struct ClassCode {
    constructor: usize,
    vtable: Vec<usize>, // Slot -> function index
    invariant: Option<usize>,
}

struct Globals<'a> {
    functions: Signatures<'a>,
    classes: Classes<'a>,
    code: HashMap<&'a str, ClassCode>,
    empty: &'a Function, // Constructor of a class that declares none
    owners: Owners,
    narrows: Narrows,
    sets: std::cell::RefCell<Vec<String>>, // Type names used by "is"
    lambdas: std::cell::RefCell<Vec<FunctionCode>>, // Function values
    first_lambda: usize, // Their index among all functions
    interfaces: HashMap<&'a str, &'a Interface>,
    names: Vec<&'a str>, // Method names used by interfaces
    enums: HashMap<&'a str, &'a Enum>,
    consts: HashMap<&'a str, &'a Expr>,
    statics: HashMap<(&'a str, &'a str), usize>, // (class, name) -> place
    static_methods: HashMap<(&'a str, &'a str), (usize, &'a Function)>,
    added: Vec<(usize, &'a str, &'a Function)>, // "extend": index, kind, code
}

struct Local {
    name: String,
    constant: bool,
}

#[derive(Default)]
struct Loop {
    breaks: Vec<usize>,    // Jumps to patch with the loop exit
    continues: Vec<usize>, // Jumps to patch with the next iteration
    tries: usize,          // "try" blocks already open around the loop
}

impl Globals<'_> {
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

pub struct Compiler<'a> {
    globals: &'a Globals<'a>,
    class: Option<&'a str>,
    extension: bool, // Compiling a method of "extend": slot 0 is "self"
    chunk: Chunk,
    locals: Vec<Local>, // Index in this list = slot in the VM
    scope_start: usize,
    loops: Vec<Loop>,
    tries: usize, // "try" blocks open here
    line: usize,
    // Set only while compiling a function
    returns_void: Option<bool>,
    return_slot: usize,
    returns: Vec<usize>, // Jumps to patch with the "ensures" checks
    // Set only while compiling "ensures"
    result_slot: Option<usize>,
    olds: Vec<(Expr, usize)>,
}

#[cfg(test)]
pub fn compile(program: &Program) -> Result<Bytecode, String> {
    compile_with(program, false)
}

/// With "nir", the functions the new path can lower are compiled through it
pub fn compile_with(program: &Program, nir: bool) -> Result<Bytecode, String> {
    let (owners, narrows) = check(program)?; // Type errors stop here, before any code runs

    let empty = Function {
        name: String::new(),
        params: Vec::new(),
        returns: Type { name: "Self".into(), of: None, nullable: false, items: Vec::new() },
        contracts: Vec::new(),
        body: Vec::new(),
        line: 0,
        native: false,
        generics: Vec::new(), throws: false, errors: Vec::new(),
    };

    // Give every function, constructor and method its index
    let classes = classes::build(program)?;
    let mut signatures = Signatures::new();
    for (index, f) in program.functions.iter().enumerate() {
        signatures.insert(f.name.as_str(), (index, f));
    }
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
    let mut statics = HashMap::new();
    let mut static_methods = HashMap::new();
    for def in &program.classes {
        for field in &def.statics {
            let place = statics.len();
            statics.insert((def.name.as_str(), field.name.as_str()), place);
        }
        for m in &def.static_methods {
            let key = (def.name.as_str(), m.function.name.as_str());
            static_methods.insert(key, (next, &m.function));
            next += 1;
        }
    }
    let mut added = Vec::new();
    for extension in &program.extensions {
        let kind = match extension.target.name.as_str() {
            "String" => "String",
            "List" => "List",
            "Char" => "Char",
            "Float" => "Float",
            "Decimal" => "Decimal",
            "Map" => "Map",
            _ => "Array",
        };
        for m in &extension.methods {
            added.push((next, kind, &m.function));
            next += 1;
        }
    }
    let enums = program.enums.iter().map(|e| (e.name.as_str(), e)).collect();
    let consts = program.consts.iter()
        .filter_map(|c| c.default.as_ref().map(|value| (c.name.as_str(), value)))
        .collect();
    let mut code = HashMap::new();
    for def in &program.classes {
        let vtable = classes[def.name.as_str()].vtable.iter()
            .map(|s| methods[&(s.owner.name.as_str(), s.method.function.name.as_str())])
            .collect();
        let constructor = methods[&(def.name.as_str(), def.name.as_str())];
        let count = def.methods.iter().filter(|m| m.function.name != def.name).count();
        let has = !classes[def.name.as_str()].invariants.is_empty();
        let invariant = has.then(|| constructor + count + 1);
        code.insert(def.name.as_str(), ClassCode { constructor, vtable, invariant });
    }
    let mut interfaces = HashMap::new();
    let mut names: Vec<&str> = Vec::new();
    for i in &program.interfaces {
        interfaces.insert(i.name.as_str(), i);
        for m in &i.methods {
            if !names.contains(&m.name.as_str()) {
                names.push(&m.name);
            }
        }
    }
    let globals = Globals {
        functions: signatures, classes, code, empty: &empty, owners, narrows, interfaces, names,
        enums, statics, static_methods, consts, added, sets: Default::default(),
        lambdas: Default::default(), first_lambda: next + 1, // After the script
    };

    // Compile in the same order as the indexes
    let mut functions = Vec::new();
    for f in &program.functions {
        functions.push(unit(&globals, f, None, false, false, &f.contracts)?);
    }
    for def in &program.classes {
        let info = &globals.classes[def.name.as_str()];
        let f = info.constructor().map_or(globals.empty, |m| &m.function);
        functions.push(unit(&globals, f, Some(info), true, false, &f.contracts)?);
        for m in def.methods.iter().filter(|m| m.function.name != def.name) {
            // An override runs with the contracts of the first declaration
            let (_, slot) = info.slot(&m.function.name).ok_or("internal error: no slot")?;
            let contracts = &slot.root.function.contracts;
            functions.push(unit(&globals, &m.function, Some(info), false, m.public, contracts)?);
        }
        if !info.invariants.is_empty() {
            functions.push(invariant_unit(&globals, info)?);
        }
    }
    for def in &program.classes {
        for m in &def.static_methods {
            let f = &m.function;
            functions.push(unit(&globals, f, None, false, false, &f.contracts)?);
        }
    }

    for &(_, kind, f) in &globals.added {
        let mut c = Compiler::new(&globals, None);
        c.extension = true;
        c.function(f, None, false, false, &f.contracts)
            .map_err(|m| format!("line {}: {m}", c.line))?;
        let name = format!("{kind}.{}", f.name);
        let arity = f.params.len() + 1;
        functions.push(FunctionCode { name, arity, is_method: false, chunk: c.chunk });
    }

    // Top-level statements run first, then main (if there is one)
    let mut script = Compiler::new(&globals, None);
    let mut statics = set_statics(&mut script, program)?;
    let mut statements = Vec::new();
    for s in &program.statements {
        statements.push(script.here());
        script.statement(s).map_err(|m| format!("line {}: {m}", script.line))?;
    }
    statements.push(script.here());
    if let Some((index, main)) = globals.functions.get("main") {
        script.line = main.line;
        for _ in &main.params {
            script.emit(Op::Args);
        }
        script.emit(Op::Call(*index));
        script.emit(Op::Pop);
    }
    let entry = functions.len();
    functions.push(FunctionCode {
        name: "script".into(), arity: 0, is_method: false, chunk: script.chunk,
    });
    let mut bodies = Vec::new();
    for test in &program.tests {
        bodies.push(unit(&globals, test, None, false, false, &[])?);
    }
    let mut callables: Vec<(usize, String)> = program.functions.iter().enumerate()
        .map(|(index, f)| (index, f.name.clone()))
        .collect();
    // Two function values on one line are told apart by their order
    let mut seen: HashMap<String, usize> = HashMap::new();
    for (place, lambda) in globals.lambdas.borrow().iter().enumerate() {
        let line = lambda.chunk.lines.first().copied().unwrap_or(0);
        let key = format!("{} {line}", lambda.name);
        let number = seen.entry(key.clone()).or_default();
        *number += 1;
        callables.push((globals.first_lambda + place, format!("{key}#{number}")));
    }
    functions.append(&mut globals.lambdas.borrow_mut());
    let mut tests = Vec::new();
    let mut roots = vec![(entry, Root::Script)];
    for (test, mut body) in program.tests.iter().zip(bodies) {
        body.name = format!("test \"{}\"", test.name);
        let index = functions.len();
        functions.push(body);
        let mut start = Compiler::new(&globals, None);
        set_statics(&mut start, program)?;
        start.line = test.line;
        start.emit(Op::Call(index));
        start.emit(Op::Pop);
        roots.push((index, Root::Test(tests.len())));
        roots.push((functions.len(), Root::Start(index)));
        tests.push((test.name.clone(), functions.len()));
        functions.push(FunctionCode {
            name: "script".into(), arity: 0, is_method: false, chunk: start.chunk,
        });
    }
    if nir {
        let extra = lower_into(&globals, program, &mut functions, &roots)?;
        callables.extend(extra.callables);
        if let Some(marks) = extra.script {
            let count = statics.len();
            for (place, (_, from, to)) in statics.iter_mut().enumerate() {
                (*from, *to) = (marks[place], marks[place + 1]);
            }
            statements = marks[count..].to_vec();
        }
    }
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

/// The NIR of the program's own functions, as "nawa ir" shows it
pub fn nir_text(program: &Program) -> Result<String, String> {
    let (owners, narrows) = check(program)?;
    let (module, _) = checked_nir(program, &owners, &narrows, 0, &[])?;
    Ok(crate::nir::print::module(&module))
}

// Replaces the code of what can be lowered, and adds what NIR makes new:
// function values and a copy of a generic function for each type
fn lower_into(
    globals: &Globals,
    program: &Program,
    functions: &mut Vec<FunctionCode>,
    roots: &[(usize, Root)],
) -> Result<Made, String> {
    let base = functions.len();
    let (module, extras) = checked_nir(program, &globals.owners, &globals.narrows, base, roots)?;
    let mut made = Made { callables: Vec::new(), script: None };
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for (place, extra) in extras.iter().enumerate() {
        if extra.fallback.is_none() {
            let number = seen.entry(&extra.key).or_default();
            *number += 1;
            made.callables.push((base + place, format!("{}#{number}", extra.key)));
        }
        let arity = module.functions[functions.len()].params.len();
        let name = extra.name.clone();
        functions.push(FunctionCode { name, arity, is_method: false, chunk: Default::default() });
    }
    for (index, f) in module.functions.iter().enumerate() {
        // The other stubs are never called: natives, and generics as written
        let unused = program.functions.get(index).map_or(false, |g| g.native || !g.generics.is_empty())
            || program.classes.iter().any(|c| c.static_methods.iter()
                .any(|m| m.function.native && f.name == format!("{}.{}", c.name, m.function.name)));
        if f.external && f.name != "?" && !unused {
            return Err(format!("internal error: '{}' was not lowered", f.name));
        }
    }
    let tables = crate::nir::bytegen::Tables {
        classes: &module.classes,
        set: &|name| globals.set_of(name),
        method: &|name| globals.names.iter().position(|n| *n == name),
    };
    for (index, f) in module.functions.iter().enumerate() {
        if !f.external {
            let (chunk, marks) = crate::nir::bytegen::chunk(f, &tables)?;
            functions[index].chunk = chunk;
            if matches!(roots.first(), Some((i, Root::Script)) if *i == index) {
                made.script = Some(marks);
            }
        }
    }
    // A copy that could not be lowered runs the code all copies can share
    for (place, extra) in extras.iter().enumerate() {
        if module.functions[base + place].external {
            let old = extra.fallback.ok_or("internal error: a function value without code")?;
            functions[base + place].chunk = functions[old].chunk.clone();
        }
    }
    Ok(made)
}

// What the new path tells the program besides the code itself
struct Made {
    callables: Vec<(usize, String)>,
    script: Option<Vec<usize>>, // Where its marks are
}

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

// Static values are set before anything runs
fn set_statics(
    script: &mut Compiler,
    program: &Program,
) -> Result<Vec<(String, usize, usize)>, String> {
    let mut set = Vec::new();
    let globals = script.globals;
    for def in &program.classes {
        for field in &def.statics {
            if let Some(value) = &field.default {
                script.line = def.line;
                script.expression(value).map_err(|m| format!("line {}: {m}", def.line))?;
                let place = globals.statics[&(def.name.as_str(), field.name.as_str())];
                script.emit(Op::StoreStatic(place));
                let from = set.last().map_or(0, |(_, _, end)| *end);
                set.push((format!("{}.{}", def.name, field.name), from, script.here()));
            }
        }
    }
    Ok(set)
}

fn unit<'a>(
    globals: &'a Globals<'a>,
    f: &'a Function,
    class: Option<&'a Info<'a>>,
    constructor: bool,
    public: bool, // A public method checks the invariants
    contracts: &'a [Contract],
) -> Result<FunctionCode, String> {
    let mut c = Compiler::new(globals, class.map(|i| i.def.name.as_str()));
    c.function(f, class, constructor, public, contracts)
        .map_err(|m| format!("line {}: {m}", c.line))?;
    let name = match class {
        Some(info) if constructor => info.def.name.clone(),
        Some(info) => format!("{}.{}", info.def.name, f.name),
        None => f.name.clone(),
    };
    let arity = f.params.len() + usize::from(class.is_some());
    let is_method = class.is_some();
    Ok(FunctionCode { name, arity, is_method, chunk: c.chunk })
}

fn invariant_unit<'a>(
    globals: &'a Globals<'a>,
    info: &'a Info<'a>,
) -> Result<FunctionCode, String> {
    let name = info.def.name.clone();
    let mut c = Compiler::new(globals, Some(info.def.name.as_str()));
    c.declare("self", true)?;
    for invariant in &info.invariants {
        c.line = invariant.line;
        c.expression(&invariant.condition)
            .map_err(|m| format!("line {}: {m}", c.line))?;
        c.emit(Op::Invariant);
    }
    c.constant(Value::Nothing);
    c.emit(Op::Return);
    Ok(FunctionCode { name, arity: 1, is_method: true, chunk: c.chunk })
}

// Finds every old(...) so its value can be saved on entry
pub fn collect_old<'e>(e: &'e Expr, found: &mut Vec<&'e Expr>) {
    match e {
        Expr::Old(inner) => found.push(&**inner),
        Expr::Unary(_, a) | Expr::Field(a, _) | Expr::Is(a, _) => collect_old(a, found),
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

impl<'a> Compiler<'a> {
    fn new(globals: &'a Globals<'a>, class: Option<&'a str>) -> Self {
        Compiler {
            globals,
            class,
            extension: false,
            chunk: Chunk::default(),
            locals: Vec::new(),
            scope_start: 0,
            loops: Vec::new(),
            tries: 0,
            line: 1,
            returns_void: None,
            return_slot: 0,
            returns: Vec::new(),
            result_slot: None,
            olds: Vec::new(),
        }
    }

    fn function(
        &mut self,
        f: &Function,
        class: Option<&'a Info<'a>>,
        constructor: bool,
        public: bool,
        contracts: &[Contract],
    ) -> Compiled {
        self.line = f.line;
        let void = constructor || f.returns.name == "Void";
        self.returns_void = Some(void);
        // "self" and the parameters take the first slots, where the VM puts them
        if class.is_some() || self.extension {
            self.declare("self", true)?;
        }
        for p in &f.params {
            self.declare(&p.name, false)?;
        }
        self.return_slot = self.declare("return value", true)?;

        if public {
            self.emit(Op::CheckInvariant);
            self.emit(Op::Pop);
        }
        for c in contracts.iter().filter(|c| c.requires) {
            self.line = c.line;
            self.expression(&c.condition)?;
            self.emit(Op::Require);
        }

        let mut olds = Vec::new();
        for c in contracts.iter().filter(|c| !c.requires) {
            self.line = c.line;
            let mut found = Vec::new();
            collect_old(&c.condition, &mut found);
            for inner in found {
                self.expression(inner)?;
                let slot = self.declare(&format!("old {}", self.locals.len()), true)?;
                self.emit(Op::Store(slot));
                olds.push((inner.clone(), slot));
            }
        }

        // An error that leaves a public method must not leave a broken object:
        // the invariants are checked on that way out too
        let guard = public.then(|| self.emit(Op::Try(0)));

        // A constructor: first the parent, then this class's field defaults
        let mut skip = 0;
        if let Some(info) = class.filter(|_| constructor) {
            if let Some(parent) = &info.def.parent {
                let globals = self.globals;
                let base = &globals.classes[parent.as_str()];
                let target = base.constructor().map_or(globals.empty, |m| &m.function);
                let mut args: &[Arg] = &[];
                if let Some(StmtKind::Expr(Expr::Call(callee, given))) =
                    f.body.first().map(|s| &s.kind)
                {
                    if **callee == Expr::Super {
                        args = given;
                        skip = 1;
                    }
                }
                self.emit(Op::Load(0));
                self.arguments(target, args)?;
                self.emit(Op::Call(globals.code[parent.as_str()].constructor));
                self.emit(Op::Pop);
            }
            for field in &info.def.fields {
                if let Some(default) = &field.default {
                    let index = Self::field_index(info, &field.name)?;
                    self.emit(Op::Load(0));
                    self.isolated(default)?;
                    self.emit(Op::SetField(index));
                }
            }
        }

        self.block(&f.body[skip..])?;
        if void {
            self.constant(Value::Nothing);
            self.emit(Op::Store(self.return_slot));
        } else {
            self.emit(Op::MissingReturn);
        }

        for jump in std::mem::take(&mut self.returns) {
            self.patch(jump, self.here());
        }
        if guard.is_some() {
            self.emit(Op::EndTry);
        }
        self.olds = olds;
        self.result_slot = if void { None } else { Some(self.return_slot) };
        for c in contracts.iter().filter(|c| !c.requires) {
            self.line = c.line;
            self.expression(&c.condition)?;
            self.emit(Op::Ensure);
        }
        if public {
            self.emit(Op::CheckInvariant);
            self.emit(Op::Pop);
        }
        if constructor {
            self.emit(Op::Load(0)); // "new" gives back the object
        } else if void {
            self.constant(Value::Nothing);
        } else {
            self.emit(Op::Load(self.return_slot));
        }
        self.emit(Op::Return);
        if let Some(guard) = guard {
            self.patch(guard, self.here());
            self.emit(Op::CheckInvariant);
            self.emit(Op::Pop);
            self.emit(Op::Rethrow);
        }
        Ok(())
    }

    // Compiles an expression that must not see the current variables
    fn isolated(&mut self, e: &Expr) -> Compiled {
        let hidden = std::mem::take(&mut self.locals);
        let outer = std::mem::replace(&mut self.scope_start, 0);
        let compiled = self.expression(e);
        self.locals = hidden;
        self.scope_start = outer;
        compiled
    }

    // The class of "object" in the node "object.member"
    fn owner(&self, node: &Expr) -> Result<&'a Info<'a>, String> {
        let globals = self.globals;
        globals.owners.get(&(node as *const Expr))
            .and_then(|name| globals.classes.get(name.as_str()))
            .ok_or_else(|| "internal error: unknown object type".to_string())
    }

    // Set when the call "object.member" goes through an interface
    fn interface(&self, node: &Expr) -> Option<&'a Interface> {
        let globals = self.globals;
        globals.owners.get(&(node as *const Expr))
            .and_then(|name| globals.interfaces.get(name.as_str()).copied())
    }

    fn is_marked(&self, node: &Expr, mark: &str) -> bool {
        self.globals.owners.get(&(node as *const Expr)).map_or(false, |m| m == mark)
    }

    // The function becomes code of its own, whose first values are the captures
    fn lambda(&mut self, node: &Expr, lambda: &Lambda) -> Compiled {
        let globals = self.globals;
        let used = globals.owners.get(&(node as *const Expr))
            .and_then(|m| m.strip_prefix("captures:"))
            .ok_or("internal error: unchecked function value")?;
        let mut captures: Vec<&str> = used.split(',').filter(|n| !n.is_empty()).collect();
        if (self.class.is_some() || self.extension) && self.resolve("self").is_ok() {
            captures.retain(|n| *n != "self");
            captures.insert(0, "self");
        }

        let place = globals.lambdas.borrow().len();
        globals.lambdas.borrow_mut().push(FunctionCode::default());
        let mut c = Compiler::new(globals, self.class);
        c.extension = self.extension;
        c.line = lambda.line;
        for name in &captures {
            c.declare(name, false)?;
        }
        for p in &lambda.params {
            c.declare(&p.name, false)?;
        }
        if let Some(value) = &lambda.arrow {
            c.expression(value)?;
        } else {
            let void = lambda.returns.as_ref().map_or(false, |t| t.name == "Void");
            c.returns_void = Some(void);
            c.return_slot = c.declare("return value", true)?;
            c.block(&lambda.body)?;
            if void {
                c.constant(Value::Nothing);
                c.emit(Op::Store(c.return_slot));
            } else {
                c.emit(Op::MissingReturn);
            }
            for jump in std::mem::take(&mut c.returns) {
                c.patch(jump, c.here());
            }
            if void {
                c.constant(Value::Nothing);
            } else {
                c.emit(Op::Load(c.return_slot));
            }
        }
        c.emit(Op::Return);
        let name = format!("function value at line {}", lambda.line % crate::loader::STRIDE);
        let arity = captures.len() + lambda.params.len();
        globals.lambdas.borrow_mut()[place] =
            FunctionCode { name, arity, is_method: false, chunk: c.chunk };

        for name in &captures {
            let slot = self.resolve(name)?;
            self.emit(Op::Load(slot));
        }
        self.emit(Op::MakeClosure(globals.first_lambda + place, captures.len()));
        Ok(())
    }

    fn is_length(&self, node: &Expr) -> bool {
        let owner = self.globals.owners.get(&(node as *const Expr));
        owner.map_or(false, |name| name == "length")
    }

    // Was "value.name(...)" a method that "extend" added?
    fn added(&self, node: &Expr) -> Option<(usize, &'a str, &'a Function)> {
        let owner = self.globals.owners.get(&(node as *const Expr))?;
        let number: usize = owner.strip_prefix("added:")?.parse().ok()?;
        self.globals.added.get(number).copied()
    }

    // The checker wrote down which type this "is" asks for
    fn type_test(&self, node: &Expr) -> Result<TypeTest, String> {
        let globals = self.globals;
        let name = globals.owners.get(&(node as *const Expr))
            .and_then(|owner| owner.strip_prefix("is:"))
            .ok_or("internal error: unchecked 'is'")?;
        Ok(match name {
            "Int" => TypeTest::Int,
            "Float" => TypeTest::Float,
            "Decimal" if !globals.classes.contains_key(name) => TypeTest::Decimal,
            "UnsignedInteger64" if !globals.classes.contains_key(name) => TypeTest::ULong,
            "Bool" => TypeTest::Bool,
            "Char" => TypeTest::Char,
            "String" => TypeTest::Str,
            "List" => TypeTest::List,
            _ => TypeTest::Classes(globals.set_of(name)),
        })
    }

    // For "Type.member": ("enum" or "static", the type's name)
    fn type_member(&self, node: &Expr) -> Option<(&'a str, &'a str)> {
        let globals = self.globals;
        globals.owners.get(&(node as *const Expr))?.split_once(':')
    }

    fn static_place(&self, class: &str, name: &str) -> Result<usize, String> {
        self.globals.statics.get(&(class, name)).copied()
            .ok_or_else(|| format!("no static '{name}'"))
    }

    fn field_index(class: &Info, name: &str) -> Result<usize, String> {
        class.field(name).map(|(index, _, _)| index)
            .ok_or_else(|| format!("no field '{name}'"))
    }

    fn arguments(&mut self, f: &Function, args: &[Arg]) -> Compiled {
        let ordered = order_args(f, args)?;
        // Which parameter each value on the stack is for
        let mut pushed = Vec::new();
        // The arguments are evaluated as written, then any defaults
        for arg in args {
            let place = ordered.iter()
                .position(|given| given.map_or(false, |value| std::ptr::eq(value, &arg.value)))
                .ok_or("internal error: lost argument")?;
            self.expression(&arg.value)?;
            pushed.push(place);
        }
        for (place, (param, given)) in f.params.iter().zip(&ordered).enumerate() {
            if given.is_none() {
                let default = param.default.as_ref()
                    .ok_or_else(|| format!("missing argument '{}'", param.name))?;
                self.isolated(default)?;
                pushed.push(place);
            }
        }
        // Then put into the order the function takes them in
        if pushed.windows(2).any(|pair| pair[0] > pair[1]) {
            for place in 0..pushed.len() {
                let at = pushed.iter().position(|p| *p == place).ok_or("internal error: order")?;
                self.emit(Op::Raise(pushed.len() - 1 - at));
                let moved = pushed.remove(at);
                pushed.push(moved);
            }
        }
        Ok(())
    }

    fn call(&mut self, callee: &Expr, args: &[Arg]) -> Compiled {
        let globals = self.globals;
        match callee {
            Expr::Field(object, name) if self.added(callee).is_some() => {
                let (index, kind, f) = self.added(callee).ok_or("not added")?;
                self.expression(object)?; // Becomes "self"
                self.arguments(f, args)?;
                match Builtin::find(kind, name).filter(|_| f.native) {
                    Some(builtin) => self.emit(Op::Builtin(builtin)),
                    None => self.emit(Op::Call(index)),
                };
            }
            Expr::Field(_, name) if self.type_member(callee).is_some() => {
                let (_, class) = self.type_member(callee).ok_or("not a type")?;
                let (index, f) = *globals.static_methods.get(&(class, name.as_str()))
                    .ok_or_else(|| format!("no static '{name}'"))?;
                self.arguments(f, args)?;
                // A native function is one instruction, so errors point here
                match Builtin::find(class, name).filter(|_| f.native) {
                    Some(builtin) => self.emit(Op::Builtin(builtin)),
                    None => self.emit(Op::Call(index)),
                };
            }
            Expr::Name(name)
                if matches!(name.as_str(), "Int" | "Float" | "String")
                    || (name == "Decimal" && self.is_marked(callee, "decimal")) =>
            {
                let value = args.first().ok_or("a conversion takes one value")?;
                self.expression(&value.value)?;
                self.emit(match name.as_str() {
                    "Int" => Op::ToInt,
                    "Float" => Op::ToFloat,
                    "Decimal" => Op::ToDecimal,
                    _ => Op::ToString,
                });
            }
            Expr::Name(name) => {
                let (index, f) = *globals.functions.get(name.as_str())
                    .ok_or_else(|| format!("unknown function '{name}'"))?;
                self.arguments(f, args)?;
                self.emit(Op::Call(index));
            }
            Expr::Field(object, name) if self.interface(callee).is_some() => {
                let interface = self.interface(callee).ok_or("no interface")?;
                let signature = interface.methods.iter().find(|m| m.name == *name)
                    .ok_or_else(|| format!("no method '{name}'"))?;
                let id = globals.names.iter().position(|n| n == name)
                    .ok_or("internal error: unknown name")?;
                self.expression(object)?;
                self.arguments(signature, args)?;
                self.emit(Op::InvokeNamed(id, signature.params.len() + 1));
            }
            Expr::Field(object, name) => {
                let info = self.owner(callee)?;
                let (number, slot) = info.slot(name)
                    .ok_or_else(|| format!("no method '{name}'"))?;
                let parent_call = **object == Expr::Super;
                if parent_call {
                    let own = self.resolve("self")?;
                    self.emit(Op::Load(own));
                } else {
                    self.expression(object)?; // Becomes "self"
                }
                self.arguments(&slot.root.function, args)?;
                if parent_call {
                    // "super.f()" always runs the parent's code
                    let index = globals.code[info.def.name.as_str()].vtable[number];
                    self.emit(Op::Call(index));
                } else {
                    let count = slot.root.function.params.len() + 1;
                    self.emit(Op::Invoke(number, count));
                }
            }
            _ => return Err("this cannot be called".into()),
        }
        Ok(())
    }

    // ---------- helpers ----------
    fn emit(&mut self, op: Op) -> usize {
        self.chunk.code.push(op);
        self.chunk.lines.push(self.line);
        self.chunk.code.len() - 1
    }

    fn here(&self) -> usize {
        self.chunk.code.len()
    }

    fn patch(&mut self, at: usize, target: usize) {
        self.chunk.code[at] = match self.chunk.code[at] {
            Op::Jump(_) => Op::Jump(target),
            Op::Try(_) => Op::Try(target),
            Op::JumpIfFalse(_) => Op::JumpIfFalse(target),
            Op::JumpIfNotNull(_) => Op::JumpIfNotNull(target),
            Op::JumpIfNull(_) => Op::JumpIfNull(target),
            other => other,
        };
    }

    fn constant(&mut self, value: Value) {
        self.chunk.constants.push(value);
        self.emit(Op::Constant(self.chunk.constants.len() - 1));
    }

    fn declare(&mut self, name: &str, constant: bool) -> Result<usize, String> {
        if self.locals[self.scope_start..].iter().any(|l| l.name == name) {
            return Err(format!("'{name}' is already declared in this block"));
        }
        self.locals.push(Local { name: name.to_string(), constant });
        Ok(self.locals.len() - 1)
    }

    fn resolve(&self, name: &str) -> Result<usize, String> {
        self.locals
            .iter()
            .rposition(|l| l.name == name)
            .ok_or_else(|| format!("'{name}' is not declared"))
    }

    fn block(&mut self, statements: &[Stmt]) -> Compiled {
        let outer = self.scope_start;
        self.scope_start = self.locals.len();
        for s in statements {
            self.statement(s)?;
        }
        self.locals.truncate(self.scope_start);
        self.scope_start = outer;
        Ok(())
    }

    // ---------- statements ----------
    fn statement(&mut self, statement: &Stmt) -> Compiled {
        self.line = statement.line;
        match &statement.kind {
            StmtKind::Var { name, value, .. } => {
                // The value is compiled first: "var x = x;" is an error
                match value {
                    Some(v) => self.expression(v)?,
                    None => self.constant(Value::Nothing),
                }
                let slot = self.declare(name, false)?;
                self.emit(Op::Store(slot));
            }
            StmtKind::Unpack { names, value } => {
                self.expression(value)?;
                let tuple = self.declare(&format!("tuple {}", self.locals.len()), true)?;
                self.emit(Op::Store(tuple));
                for (position, name) in names.iter().enumerate() {
                    self.emit(Op::Load(tuple));
                    self.constant(Value::Int(position as i64));
                    self.emit(Op::GetIndex);
                    let slot = self.declare(name, false)?;
                    self.emit(Op::Store(slot));
                }
            }
            StmtKind::Const { name, value, .. } => {
                self.expression(value)?;
                let slot = self.declare(name, true)?;
                self.emit(Op::Store(slot));
            }
            StmtKind::Assign { target, op, value } => {
                let arithmetic = match op {
                    AssignOp::Set => None,
                    AssignOp::Add => Some(Op::Add),
                    AssignOp::Sub => Some(Op::Sub),
                    AssignOp::Mul => Some(Op::Mul),
                    AssignOp::Div => Some(Op::Div),
                    AssignOp::Rem => Some(Op::Rem),
                    AssignOp::BitOr => Some(Op::BitOr),
                    AssignOp::BitXor => Some(Op::BitXor),
                    AssignOp::BitAnd => Some(Op::BitAnd),
                    AssignOp::Shl => Some(Op::Shl),
                    AssignOp::Shr => Some(Op::Shr),
                    AssignOp::Pow => Some(Op::Pow),
                };
                match target {
                    Expr::Name(name) => {
                        let slot = self.resolve(name)?;
                        if self.locals[slot].constant {
                            return Err(format!("cannot change the constant '{name}'"));
                        }
                        if arithmetic.is_some() {
                            self.emit(Op::Load(slot));
                        }
                        self.expression(value)?;
                        if let Some(op) = arithmetic {
                            self.emit(op);
                            self.fit(target);
                        }
                        self.emit(Op::Store(slot));
                    }
                    Expr::Field(_, name) if self.type_member(target).is_some() => {
                        let (_, class) = self.type_member(target).ok_or("not a type")?;
                        let place = self.static_place(class, name)?;
                        if arithmetic.is_some() {
                            self.emit(Op::LoadStatic(place));
                        }
                        self.expression(value)?;
                        if let Some(op) = arithmetic {
                            self.emit(op);
                            self.fit(target);
                        }
                        self.emit(Op::StoreStatic(place));
                    }
                    Expr::Field(object, name) => {
                        let index = Self::field_index(self.owner(target)?, name)?;
                        self.expression(object)?;
                        if arithmetic.is_some() {
                            self.emit(Op::Dup);
                            self.emit(Op::GetField(index));
                        }
                        self.expression(value)?;
                        if let Some(op) = arithmetic {
                            self.emit(op);
                            self.fit(target);
                        }
                        self.emit(Op::SetField(index));
                    }
                    Expr::Index(array, index) => {
                        self.expression(array)?;
                        self.expression(index)?;
                        if arithmetic.is_some() {
                            self.emit(Op::Dup2);
                            self.emit(Op::GetIndex);
                        }
                        self.expression(value)?;
                        if let Some(op) = arithmetic {
                            self.emit(op);
                            self.fit(target);
                        }
                        self.emit(Op::SetIndex);
                    }
                    _ => return Err("cannot assign to this".into()),
                }
            }
            StmtKind::If { branches, otherwise } => {
                let mut exits = Vec::new();
                for (condition, body) in branches {
                    self.expression(condition)?;
                    let skip = self.emit(Op::JumpIfFalse(0));
                    self.block(body)?;
                    exits.push(self.emit(Op::Jump(0)));
                    self.patch(skip, self.here());
                }
                self.block(otherwise)?;
                for exit in exits {
                    self.patch(exit, self.here());
                }
            }
            StmtKind::While { condition, body } => {
                let top = self.here();
                self.expression(condition)?;
                let exit = self.emit(Op::JumpIfFalse(0));
                self.loops.push(Loop { tries: self.tries, ..Loop::default() });
                self.block(body)?;
                self.emit(Op::Jump(top));
                self.patch(exit, self.here());
                self.close_loop(top);
            }
            StmtKind::For { name, from, to, inclusive, body } => {
                let outer = self.scope_start;
                let mark = self.locals.len();
                self.scope_start = mark;

                self.expression(from)?;
                self.emit(Op::CheckInt);
                self.expression(to)?;
                self.emit(Op::CheckInt);
                // A space in the name means user code can never reach it
                let end = self.declare("for end", true)?;
                let counter = self.declare(name, false)?;
                self.emit(Op::Store(end));
                self.emit(Op::Store(counter));

                let top = self.here();
                self.emit(Op::Load(counter));
                self.emit(Op::Load(end));
                self.emit(if *inclusive { Op::LessEq } else { Op::Less });
                let exit = self.emit(Op::JumpIfFalse(0));
                self.loops.push(Loop { tries: self.tries, ..Loop::default() });
                self.block(body)?;
                let step = self.here();
                self.emit(Op::Load(counter));
                self.constant(Value::Int(1));
                self.emit(Op::Add);
                self.emit(Op::Store(counter));
                self.emit(Op::Jump(top));
                self.patch(exit, self.here());
                self.close_loop(step);

                self.locals.truncate(mark);
                self.scope_start = outer;
            }
            StmtKind::ForEach { name, items, body } => {
                let outer = self.scope_start;
                let mark = self.locals.len();
                self.scope_start = mark;

                // The loop visits the elements as they are now, so adding or
                // removing inside it is safe
                self.expression(items)?;
                self.emit(Op::Builtin(Builtin::Copy));
                let array = self.declare("for array", true)?;
                self.emit(Op::Store(array));
                let end = self.declare("for end", true)?;
                self.emit(Op::Load(array));
                self.emit(Op::Length);
                self.emit(Op::Store(end));
                let index = self.declare("for index", true)?;
                self.constant(Value::Int(0));
                self.emit(Op::Store(index));
                let item = self.declare(name, false)?;

                let top = self.here();
                self.emit(Op::Load(index));
                self.emit(Op::Load(end));
                self.emit(Op::Less);
                let exit = self.emit(Op::JumpIfFalse(0));
                self.emit(Op::Load(array));
                self.emit(Op::Load(index));
                self.emit(Op::GetIndex);
                self.emit(Op::Store(item));
                self.loops.push(Loop { tries: self.tries, ..Loop::default() });
                self.block(body)?;
                let step = self.here();
                self.emit(Op::Load(index));
                self.constant(Value::Int(1));
                self.emit(Op::Add);
                self.emit(Op::Store(index));
                self.emit(Op::Jump(top));
                self.patch(exit, self.here());
                self.close_loop(step);

                self.locals.truncate(mark);
                self.scope_start = outer;
            }
            StmtKind::Assert(value) => match value {
                Expr::Binary(left, BinaryOp::Eq, right) => {
                    self.expression(left)?;
                    self.expression(right)?;
                    self.emit(Op::AssertEq);
                }
                _ => {
                    self.expression(value)?;
                    self.emit(Op::Assert);
                }
            },
            StmtKind::Throw(value) => {
                self.expression(value)?;
                self.emit(Op::Throw);
            }
            StmtKind::Try { body, catches } => {
                let handler = self.emit(Op::Try(0));
                self.tries += 1;
                self.block(body)?;
                self.tries -= 1;
                self.emit(Op::EndTry);
                let mut exits = vec![self.emit(Op::Jump(0))];
                // The error is on the stack while the catches are tried
                self.patch(handler, self.here());
                for c in catches {
                    self.line = c.line;
                    self.emit(Op::Dup);
                    let set = self.globals.set_of(&c.ty.name);
                    self.emit(Op::Is(TypeTest::Classes(set)));
                    let next = self.emit(Op::JumpIfFalse(0));
                    let outer = self.scope_start;
                    let mark = self.locals.len();
                    self.scope_start = mark;
                    let slot = self.declare(&c.name, false)?;
                    self.emit(Op::Store(slot));
                    self.block(&c.body)?;
                    self.locals.truncate(mark);
                    self.scope_start = outer;
                    exits.push(self.emit(Op::Jump(0)));
                    self.patch(next, self.here());
                }
                self.emit(Op::Rethrow);
                for exit in exits {
                    self.patch(exit, self.here());
                }
            }
            StmtKind::Break => {
                self.leave_tries(self.loops.last().map_or(0, |l| l.tries));
                let jump = self.emit(Op::Jump(0));
                self.loops.last_mut().ok_or("'break' outside a loop")?.breaks.push(jump);
            }
            StmtKind::Continue => {
                self.leave_tries(self.loops.last().map_or(0, |l| l.tries));
                let jump = self.emit(Op::Jump(0));
                self.loops.last_mut().ok_or("'continue' outside a loop")?.continues.push(jump);
            }
            StmtKind::MacroCall { .. } => return Err("internal error: macro not expanded".into()),
            StmtKind::Block(body) => self.block(body)?,
            StmtKind::Expr(e) => {
                self.expression(e)?;
                self.emit(Op::Pop);
            }
            StmtKind::Return(value) => {
                let Some(void) = self.returns_void else {
                    return Err("'return' outside a function".into());
                };
                match (value, void) {
                    (Some(v), false) => self.expression(v)?,
                    (None, true) => self.constant(Value::Nothing),
                    (Some(_), true) => return Err("a Void function cannot return a value".into()),
                    (None, false) => return Err("'return' needs a value here".into()),
                }
                self.emit(Op::Store(self.return_slot));
                self.leave_tries(0);
                let jump = self.emit(Op::Jump(0));
                self.returns.push(jump);
            }
            StmtKind::GroupAssign { fields, values } => {
                let globals = self.globals;
                let class = self.class.and_then(|name| globals.classes.get(name))
                    .ok_or("group assignment is only for methods")?;
                // All values are computed before any field changes
                let mark = self.locals.len();
                let mut temps = Vec::new();
                for value in values {
                    self.expression(value)?;
                    let slot = self.declare(&format!("temp {}", self.locals.len()), true)?;
                    self.emit(Op::Store(slot));
                    temps.push(slot);
                }
                let object = self.resolve("self")?;
                for (name, temp) in fields.iter().zip(temps) {
                    self.emit(Op::Load(object));
                    self.emit(Op::Load(temp));
                    self.emit(Op::SetField(Self::field_index(class, name)?));
                }
                self.locals.truncate(mark);
            }
        }
        Ok(())
    }

    // A jump out of "try" blocks closes them on the way
    fn leave_tries(&mut self, keep: usize) {
        for _ in keep..self.tries {
            self.emit(Op::EndTry);
        }
    }

    fn close_loop(&mut self, next: usize) {
        if let Some(finished) = self.loops.pop() {
            for jump in finished.breaks {
                self.patch(jump, self.here());
            }
            for jump in finished.continues {
                self.patch(jump, next);
            }
        }
    }

    // ---------- expressions ----------
    fn expression(&mut self, expression: &Expr) -> Compiled {
        self.value_of(expression)?;
        self.fit(expression);
        Ok(())
    }

    // Checks the value on top of the stack, if it goes into a sized type
    fn fit(&mut self, node: &Expr) {
        if let Some(limit) = self.globals.narrows.get(&(node as *const Expr)) {
            let limit = *limit;
            self.emit(Op::Fit(limit));
        }
    }

    fn value_of(&mut self, expression: &Expr) -> Compiled {
        match expression {
            Expr::Int(v) => self.constant(Value::Int(*v)),
            Expr::Float(v) => self.constant(Value::Float(*v)),
            Expr::Decimal(text) => {
                let value = Decimal::parse(text).ok_or("internal error: bad Decimal")?;
                self.constant(Value::Decimal(value.into()));
            }
            Expr::Bool(v) => self.constant(Value::Bool(*v)),
            Expr::Null => self.constant(Value::Null),
            Expr::Char(v) => self.constant(Value::Char(*v)),
            Expr::Str(text) => self.constant(Value::Str(text.as_str().into())),
            Expr::Interpolation(parts) => {
                for part in parts {
                    self.expression(part)?;
                }
                self.emit(Op::Concat(parts.len()));
            }
            Expr::Name(name) if self.is_marked(expression, "fn") => {
                let (index, _) = *self.globals.functions.get(name.as_str())
                    .ok_or("internal error: unknown function")?;
                self.emit(Op::MakeClosure(index, 0));
            }
            Expr::Lambda(lambda) => self.lambda(expression, lambda)?,
            // The checker marks the names that mean a top-level constant
            Expr::Name(name) if self.is_marked(expression, "const") => {
                let value = *self.globals.consts.get(name.as_str())
                    .ok_or("internal error: unknown constant")?;
                self.expression(value)?;
            }
            Expr::Name(name) => {
                let slot = self.resolve(name)?;
                self.emit(Op::Load(slot));
            }
            Expr::Unary(op, inner) => {
                self.expression(inner)?;
                self.emit(match op {
                    UnaryOp::Not => Op::Not,
                    UnaryOp::Neg => Op::Neg,
                    UnaryOp::BitNot => Op::BitNot,
                });
            }
            // "and" / "or" skip the right side when the left decides
            Expr::Binary(left, BinaryOp::And, right) => {
                self.expression(left)?;
                let no = self.emit(Op::JumpIfFalse(0));
                self.expression(right)?;
                self.emit(Op::CheckBool);
                let done = self.emit(Op::Jump(0));
                self.patch(no, self.here());
                self.constant(Value::Bool(false));
                self.patch(done, self.here());
            }
            Expr::Binary(left, BinaryOp::Or, right) => {
                self.expression(left)?;
                let try_right = self.emit(Op::JumpIfFalse(0));
                self.constant(Value::Bool(true));
                let done = self.emit(Op::Jump(0));
                self.patch(try_right, self.here());
                self.expression(right)?;
                self.emit(Op::CheckBool);
                self.patch(done, self.here());
            }
            Expr::Binary(left, op, right) => {
                self.expression(left)?;
                self.expression(right)?;
                self.emit(match op {
                    BinaryOp::Add => Op::Add,
                    BinaryOp::Sub => Op::Sub,
                    BinaryOp::Mul => Op::Mul,
                    BinaryOp::Div => Op::Div,
                    BinaryOp::Rem => Op::Rem,
                    BinaryOp::BitOr => Op::BitOr,
                    BinaryOp::BitXor => Op::BitXor,
                    BinaryOp::BitAnd => Op::BitAnd,
                    BinaryOp::Shl => Op::Shl,
                    BinaryOp::Shr => Op::Shr,
                    BinaryOp::Pow => Op::Pow,
                    BinaryOp::Eq => Op::Eq,
                    BinaryOp::NotEq => Op::NotEq,
                    BinaryOp::Less => Op::Less,
                    BinaryOp::LessEq => Op::LessEq,
                    BinaryOp::Greater => Op::Greater,
                    BinaryOp::GreaterEq => Op::GreaterEq,
                    BinaryOp::And | BinaryOp::Or => unreachable!("handled above"),
                });
            }
            // "Byte(x)"
            Expr::Call(callee, args) if self.is_marked(callee, "limit") => {
                self.expression(&args[0].value)?;
                self.fit(callee);
            }
            Expr::Call(callee, args) if self.is_marked(callee, "charfrom") => {
                self.expression(&args[0].value)?;
                self.emit(Op::Builtin(Builtin::CharFrom));
            }
            // "Color.from(value)": the value itself if a member has it, or null
            Expr::Call(callee, args) if self.globals.owners
                .get(&(&**callee as *const Expr))
                .map_or(false, |m| m.starts_with("from:")) =>
            {
                let globals = self.globals;
                let owner = globals.owners[&(&**callee as *const Expr)].trim_start_matches("from:");
                self.expression(&args[0].value)?;
                let mut found = Vec::new();
                for (_, value) in &globals.enums[owner].members {
                    self.emit(Op::Dup);
                    self.expression(value)?;
                    self.emit(Op::Eq);
                    let next = self.emit(Op::JumpIfFalse(0));
                    found.push(self.emit(Op::Jump(0)));
                    self.patch(next, self.here());
                }
                self.emit(Op::Pop);
                self.constant(Value::Null);
                for jump in found {
                    self.patch(jump, self.here());
                }
            }
            Expr::Call(callee, args) if self.is_marked(expression, "value") => {
                self.expression(callee)?;
                for a in args {
                    self.expression(&a.value)?;
                }
                self.emit(Op::CallValue(args.len()));
            }
            Expr::Call(callee, args) => self.call(callee, args)?,
            Expr::Safe(object, body) => {
                self.expression(object)?;
                let skip = self.emit(Op::JumpIfNull(0));
                self.expression(body)?; // "It" is already on the stack
                self.patch(skip, self.here());
            }
            Expr::It => {}
            Expr::Map(pairs) => {
                for (key, value) in pairs {
                    self.expression(key)?;
                    self.expression(value)?;
                }
                self.emit(Op::NewMap(pairs.len()));
            }
            // A tuple runs as an array that the checker never lets change
            Expr::Tuple(items) => {
                for item in items {
                    self.expression(item)?;
                }
                self.emit(Op::NewArray(items.len()));
            }
            Expr::Is(value, _) => {
                self.expression(value)?;
                let test = self.type_test(expression)?;
                self.emit(Op::Is(test));
            }
            // The right side runs only when the left one is null
            Expr::Coalesce(left, right) => {
                self.expression(left)?;
                let done = self.emit(Op::JumpIfNotNull(0));
                self.expression(right)?;
                self.patch(done, self.here());
            }
            Expr::SelfRef => {
                let slot = self.resolve("self")?;
                self.emit(Op::Load(slot));
            }
            Expr::Match { subject, arms, otherwise } => {
                // The subject stays on the stack until a case matches
                self.expression(subject)?;
                let mut exits = Vec::new();
                for arm in arms {
                    // Each value that fits jumps to the arm; the rest fall through
                    let mut matched = Vec::new();
                    for pattern in &arm.patterns {
                        let tests = match pattern {
                            Pattern::Value(v) => vec![(v, Op::Eq)],
                            Pattern::Range(a, b) => vec![(a, Op::GreaterEq), (b, Op::LessEq)],
                        };
                        let mut failed = Vec::new();
                        for (bound, test) in tests {
                            self.emit(Op::Dup);
                            self.expression(bound)?;
                            self.emit(test);
                            failed.push(self.emit(Op::JumpIfFalse(0)));
                        }
                        matched.push(self.emit(Op::Jump(0)));
                        for jump in failed {
                            self.patch(jump, self.here());
                        }
                    }
                    let next = self.emit(Op::Jump(0));
                    for jump in matched {
                        self.patch(jump, self.here());
                    }
                    let mut refused = None;
                    if let Some(guard) = &arm.guard {
                        self.expression(guard)?;
                        refused = Some(self.emit(Op::JumpIfFalse(0)));
                    }
                    self.emit(Op::Pop);
                    self.expression(&arm.value)?;
                    exits.push(self.emit(Op::Jump(0)));
                    self.patch(next, self.here());
                    if let Some(jump) = refused {
                        self.patch(jump, self.here());
                    }
                }
                self.emit(Op::Pop);
                match otherwise {
                    Some(value) => self.expression(value)?,
                    // The checker proved that a case always matches
                    None => self.constant(Value::Nothing),
                }
                for jump in exits {
                    self.patch(jump, self.here());
                }
            }
            Expr::Array(items) => {
                for item in items {
                    self.expression(item)?;
                }
                // The checker marks the literals that build a List
                let list = self.globals.owners.contains_key(&(expression as *const Expr));
                self.emit(if list { Op::NewList(items.len()) } else { Op::NewArray(items.len()) });
            }
            Expr::Index(array, index) => {
                self.expression(array)?;
                self.expression(index)?;
                self.emit(Op::GetIndex);
            }
            Expr::Slice(whole, from, to, inclusive) => {
                self.expression(whole)?;
                self.expression(from)?;
                self.expression(to)?;
                self.emit(Op::Slice(*inclusive));
            }
            Expr::Field(_, name) if self.type_member(expression).is_some() => {
                let (kind, owner) = self.type_member(expression).ok_or("not a type")?;
                if kind == "static" {
                    let place = self.static_place(owner, name)?;
                    self.emit(Op::LoadStatic(place));
                } else {
                    let globals = self.globals;
                    let (_, value) = globals.enums[owner].members.iter()
                        .find(|(m, _)| m == name)
                        .ok_or("internal error: unknown enum value")?;
                    self.expression(value)?;
                }
            }
            Expr::Field(object, _) if self.is_length(expression) => {
                self.expression(object)?; // Only "length"
                self.emit(Op::Length);
            }
            Expr::Field(object, name) => {
                let index = Self::field_index(self.owner(expression)?, name)?;
                self.expression(object)?;
                self.emit(Op::GetField(index));
            }
            Expr::New { class, args, .. } => {
                let globals = self.globals;
                let info = globals.classes.get(class.as_str())
                    .ok_or_else(|| format!("unknown class '{class}'"))?;
                let target = info.constructor().map_or(globals.empty, |m| &m.function);
                self.emit(Op::New(info.index));
                self.arguments(target, args)?;
                let code = &globals.code[class.as_str()];
                self.emit(Op::Call(code.constructor));
                if let Some(check) = code.invariant {
                    self.emit(Op::Dup);
                    self.emit(Op::Call(check));
                    self.emit(Op::Pop);
                }
            }
            Expr::ResultValue => {
                let slot = self.result_slot.ok_or("'result' is only for 'ensures' of a non-Void function")?;
                self.emit(Op::Load(slot));
            }
            Expr::Old(inner) => {
                let slot = self.olds.iter().find(|(e, _)| e == &**inner).map(|(_, slot)| *slot)
                    .ok_or("'old' is only allowed in 'ensures'")?;
                self.emit(Op::Load(slot));
            }
            _ => return Err("this expression is not supported yet".into()),
        }
        Ok(())
    }
}
