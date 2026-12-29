// EXPERIMENTAL (proof of concept): a "NIR module" is a whole program as NIR,
// written by the compiler in Nawa (selfhost/module.nw) and run here by the VM.
// It is the seam between a front end in Nawa and the backends in Rust.
//
// The text is one item per line, fields separated by tabs. The first line holds
// the version. Three steps, each with a type of its own, so none can be left out:
//
//   read      text -> Unchecked   the form is right and within the limits
//   check     Unchecked -> Checked   types, registers, calls, natives
//   bytecode  Checked -> what the VM runs
//
// A checked module is well formed, NOT harmless: it can do all that a program
// can do (files, processes), and may loop or use memory without end. Run only
// modules you would run as a .nw program.
//
// Only a part of NIR is carried: functions, locals, plain values. There are no
// classes, statics, tests or "try" yet.
use crate::bytecode::{Bytecode, FunctionCode};
use crate::limits::Limit;
use crate::nir::*;
use crate::loader::LIBRARY;
use crate::sources::{SourceFile, STRIDE};
use crate::vm::Shapes;
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

const VERSION: &str = "5";
const SIZED: [&str; 10] = [
    "Bit", "Byte", "Int8", "Short", "Word", "Int32", "UnsignedInteger32", "Float32",
    "AnsiCharacter", "WideCharacter",
];
const MAX_CLASSES: usize = 2_000;     // Of classes and of interfaces
const MAX_MEMBERS: usize = 1_000;     // Fields or methods of one class

// Limits far above any real program, so a wrong file cannot ask for huge
// amounts of memory or time before it is refused
const MAX_BYTES: usize = 64 << 20;
const MAX_FILES: usize = 10_000;
const MAX_FUNCTIONS: usize = 50_000;
const MAX_REGISTERS: usize = 100_000; // Of one function; locals too
const MAX_BLOCKS: usize = 50_000;     // Of one function
const MAX_INSTRUCTIONS: usize = 2_000_000; // Of the whole module
const MAX_STATE: usize = 200_000_000; // Blocks times registers and locals
const MAX_PARTS: usize = 256;         // Of one tuple, or parameters
const MAX_SOURCE: u64 = 16 << 20;     // Of a file quoted in an error report

/// A module that was read and has the right form. Its types are not checked yet
pub struct Unchecked {
    module: Module,
    entry: usize,
    files: Vec<String>, // In the order that line numbers count them
    invariants: Vec<Option<usize>>, // Of each class: the function that checks
    methods: Vec<bool>,             // Of each function: does it run on an object?
    tests: Vec<(String, usize)>,    // Name, and the function that runs it
    // Of each function: the name calls use, which no other function has
    unique: Vec<String>,
    // A REPL session's script: the block each part starts at, and the static
    // value that starts there ("-" for a statement)
    marks: Vec<(usize, String)>,
}

/// A module that passed "check"
pub struct Checked(Unchecked);

impl Checked {
    /// The source files, as line numbers count them
    pub fn files(&self) -> &[String] {
        &self.0.files
    }
}

// A function as read: calls still hold names, as a function may come later
// A class as written; its methods are names until all functions are read
struct ClassDraft {
    class: Class,
    parent: Option<String>,
    methods: Vec<String>,
    invariant: Option<String>,
}

// A slot of a generic method: no code of its own, so nothing can call it
const NONE: usize = usize::MAX;

// The place of a call that ends its block, not one of its instructions
const TERMINATOR: usize = usize::MAX;

// "test start name": the function that runs one "test" block
struct TestDraft {
    start: String,
    name: String,
}

struct Draft {
    function: Function,
    method: bool,
    calls: Vec<(usize, usize, String)>, // Block, instruction and the name called
    shown: Option<String>,              // What reports say, if not the name
    marks: Vec<(usize, String)>,        // "mark" lines
}

pub fn read(text: &str) -> Result<Unchecked, String> {
    if text.len() > MAX_BYTES {
        return Err("the module is too large".into());
    }
    let mut instructions = 0;
    let mut lines = text.lines();
    let first: Vec<&str> = lines.next().unwrap_or("").split('\t').collect();
    match first[..] {
        ["nawa-module", VERSION] => {}
        ["nawa-module", other] => {
            return Err(format!("module version {other} is not supported (only {VERSION})"))
        }
        _ => return Err("not a Nawa module".into()),
    }
    let mut files = Vec::new();
    let mut drafts: Vec<Draft> = Vec::new();
    let mut ended = false;
    let mut names = Names::default();
    let mut classes: Vec<ClassDraft> = Vec::new();
    let mut current: Option<usize> = None; // The class that "in" opened
    let mut tests: Vec<TestDraft> = Vec::new();
    for (number, line) in lines.enumerate() {
        let fields: Vec<&str> = line.split('\t').collect();
        let at = |e: String| format!("module line {}: {e}", number + 2);
        if ended {
            return Err(at("text after the end".into()));
        }
        match fields[0] {
            "file" if files.len() < MAX_FILES => {
                let name = field(&fields, 1).map_err(at)?;
                if name.chars().any(char::is_control) {
                    return Err(at("a control character in a file name".into()));
                }
                files.push(name.to_string())
            }
            "function" if drafts.len() < MAX_FUNCTIONS => {
                drafts.push(function(&fields, &names).map_err(at)?)
            }
            "file" | "function" => return Err(at("too many files or functions".into())),
            "iface" | "class" if !drafts.is_empty() || current.is_some() => {
                return Err(at("names are declared before they are used".into()))
            }
            "iface" if names.interfaces.len() < MAX_CLASSES => {
                names.interfaces.push(field(&fields, 1).map_err(at)?.to_string())
            }
            "class" if names.classes.len() < MAX_CLASSES => {
                classes.push(class(&fields, &names).map_err(at)?);
                names.classes.push(field(&fields, 1).map_err(at)?.to_string());
            }
            "iface" | "class" => return Err(at("too many classes".into())),
            "static" if drafts.is_empty() && names.statics.len() < MAX_CLASSES => {
                let name = field(&fields, 1).map_err(at)?.to_string();
                let kind = kind(field(&fields, 2).map_err(at)?, &names).map_err(at)?;
                if names.a_static(&name).is_ok() {
                    return Err(at(format!("the static '{name}' is written twice")));
                }
                names.statics.push((name, kind));
            }
            "in" if drafts.is_empty() => {
                current = Some(names.class(field(&fields, 1).map_err(at)?).map_err(at)?)
            }
            "field" | "method" | "meets" | "invariant" if drafts.is_empty() => {
                let place = current.ok_or_else(|| at("no class yet".into()))?;
                member(&mut classes[place], &fields, &names).map_err(at)?;
            }
            "test" if tests.len() < MAX_FUNCTIONS => tests.push(TestDraft {
                start: field(&fields, 1).map_err(at)?.to_string(),
                name: field(&fields, 2).map_err(at)?.to_string(),
            }),
            "end-module" => {
                let said = number_of(&fields, 1).map_err(at)?;
                if said != drafts.len() {
                    return Err(at(format!("{said} functions were written, {} read", drafts.len())));
                }
                ended = true;
            }
            _ => {
                let draft = drafts.last_mut().ok_or_else(|| at("no function yet".into()))?;
                instructions += usize::from(fields[0] == "i");
                if instructions > MAX_INSTRUCTIONS {
                    return Err(at("too many instructions".into()));
                }
                inside(draft, &fields, &names).map_err(at)?;
            }
        }
    }
    if !ended {
        return Err("the module is cut short".into());
    }
    link(classes, names.statics, drafts, tests, files)
}

// "class Name Parent|- record": a parent is a class declared before this one
fn class(fields: &[&str], names: &Names) -> Result<ClassDraft, String> {
    let name = field(fields, 1)?.to_string();
    if names.class(&name).is_ok() {
        return Err(format!("the class '{name}' is written twice"));
    }
    let parent = match field(fields, 2)? {
        "-" => None,
        // It may be declared later: the number is set when all are known
        other => Some(other.to_string()),
    };
    let class = Class {
        name,
        fields: Vec::new(),
        methods: Vec::new(),
        parent: None,
        record: field(fields, 3)? == "true",
        invariants: false,
        interfaces: Vec::new(),
    };
    Ok(ClassDraft { class, methods: Vec::new(), invariant: None, parent })
}

// A line of the class that "in" opened
fn member(draft: &mut ClassDraft, fields: &[&str], names: &Names) -> Result<(), String> {
    let class = &mut draft.class;
    if class.fields.len() + draft.methods.len() + class.interfaces.len() >= MAX_MEMBERS {
        return Err("a class is too large".into());
    }
    match fields[0] {
        "field" => {
            let kind = kind(field(fields, 2)?, names)?;
            class.fields.push((field(fields, 1)?.to_string(), kind));
        }
        "method" => draft.methods.push(field(fields, 1)?.to_string()),
        "meets" => class.interfaces.push(field(fields, 1)?.to_string()),
        _ => {
            class.invariants = true;
            draft.invariant = Some(field(fields, 1)?.to_string());
        }
    }
    Ok(())
}

// Turns the names called into numbers, and finds where to start
fn link(
    classes: Vec<ClassDraft>,
    statics: Vec<(String, Type)>,
    drafts: Vec<Draft>,
    tests: Vec<TestDraft>,
    files: Vec<String>,
) -> Result<Unchecked, String> {
    let mut places: HashMap<String, usize> = HashMap::new();
    for (place, draft) in drafts.iter().enumerate() {
        if places.insert(draft.function.name.clone(), place).is_some() {
            return Err(format!("'{}' is written twice", draft.function.name));
        }
    }
    let entry = *places.get("@script").ok_or("the module has no '@script' to start")?;
    let find = |name: &String| {
        places.get(name).copied().ok_or_else(|| format!("'{name}' is not in the module"))
    };
    let numbers: HashMap<String, usize> = classes.iter().enumerate()
        .map(|(place, draft)| (draft.class.name.clone(), place))
        .collect();
    let mut linked = Vec::new();
    let mut invariants = Vec::new();
    for draft in classes {
        let mut class = draft.class;
        class.methods = draft.methods.iter()
            .map(|name| if name == "-" { Ok(NONE) } else { find(name) })
            .collect::<Result<_, _>>()?;
        if let Some(parent) = &draft.parent {
            let place = numbers.get(parent).ok_or_else(|| format!("no class '{parent}'"))?;
            class.parent = Some(*place);
        }
        invariants.push(draft.invariant.as_ref().map(find).transpose()?);
        linked.push(class);
    }
    let tests = tests.into_iter()
        .map(|test| Ok((test.name, find(&test.start)?)))
        .collect::<Result<Vec<_>, String>>()?;
    let mut functions = Vec::new();
    let mut methods = Vec::new();
    let mut unique = Vec::new();
    let mut marks = Vec::new();
    for (place, draft) in drafts.into_iter().enumerate() {
        methods.push(draft.method);
        unique.push(draft.function.name.clone());
        if place == entry {
            marks = draft.marks;
        } else if !draft.marks.is_empty() {
            return Err("only '@script' has marks".into());
        }
        let mut function = draft.function;
        if let Some(shown) = draft.shown {
            function.name = shown;
        }
        // Errors and stack traces call the function of an invariant by the class
        if let Some(class) = invariants.iter().position(|i| *i == Some(place)) {
            function.name = linked[class].name.clone();
        }
        // "|3" after a name only keeps it apart from another of the same line.
        // A function value of the library itself is left out of stack traces
        if let Some(cut) = function.name.rfind('|') {
            function.name.truncate(cut);
            let line = function.blocks.iter().flat_map(|b| &b.code).map(|i| i.line).find(|l| *l > 0);
            if line.is_some_and(|l| l / STRIDE >= LIBRARY) {
                function.name.clear();
            }
        }
        for (block, inst, name) in draft.calls {
            let place = *places.get(&name).ok_or_else(|| format!("'{name}' is not in the module"))?;
            let block = &mut function.blocks[block];
            if inst == TERMINATOR {
                if let Some(Terminator::Invoke { callee, .. }) = &mut block.end {
                    *callee = Callee::Function(place);
                }
                continue;
            }
            match &mut block.code[inst].op {
                Op::Call(callee, _) => *callee = Callee::Function(place),
                Op::Closure(target, _) => *target = place,
                _ => return Err("internal error: not a call".into()),
            }
        }
        functions.push(function);
    }
    let module = Module { classes: linked, statics, functions };
    Ok(Unchecked { module, entry, files, invariants, methods, tests, unique, marks })
}

/// Checks all that the VM counts on: registers made before use, types that
/// agree, calls that match the function or the runtime method they name
pub fn check(unchecked: Unchecked) -> Result<Checked, String> {
    let invalid = |e: String| format!("the module is not valid: {e}");
    let mut state = 0usize;
    for f in &unchecked.module.functions {
        let size = f.blocks.len().saturating_mul(f.regs.len() + f.locals.len() + 1);
        state = state.saturating_add(size);
    }
    if state > MAX_STATE {
        return Err(invalid("too large to check".into()));
    }
    let entry = &unchecked.module.functions[unchecked.entry];
    if !entry.params.is_empty() || entry.returns != Type::Void {
        return Err(invalid("'@script' takes nothing and gives nothing".into()));
    }
    classes_agree(&unchecked).map_err(invalid)?;
    for (name, start) in &unchecked.tests {
        let start = &unchecked.module.functions[*start];
        if !start.params.is_empty() || start.returns != Type::Void {
            return Err(invalid(format!("the test '{name}' takes nothing and gives nothing")));
        }
    }
    verify::module(&unchecked.module).map_err(invalid)?;
    for f in &unchecked.module.functions {
        natives_match(f).map_err(|e| invalid(format!("in '{}': {e}", f.name)))?;
    }
    Ok(Checked(unchecked))
}

// An object of a class is also used as one of its parents: what the parent has
// must be there, at the same places and with the same types
fn classes_agree(unchecked: &Unchecked) -> Result<(), String> {
    let module = &unchecked.module;
    let classes = &module.classes;
    // Is "from" the class itself or above it? Also false for a circle
    let descends = |mut at: usize, from: usize| {
        for _ in 0..=classes.len() {
            if at == from {
                return true;
            }
            let Some(parent) = classes[at].parent else { break };
            at = parent;
        }
        false
    };
    // A function of a class takes an object of it (or of a class above) first
    let takes = |index: usize, class: usize| -> Option<(Vec<&Type>, &Type)> {
        let f = &module.functions[index];
        let params: Vec<&Type> = f.params.iter().map(|r| f.regs.get(r.0)).collect::<Option<_>>()?;
        match params.first() {
            Some(Type::Obj(owner)) if descends(class, *owner) => {
                Some((params[1..].to_vec(), &f.returns))
            }
            _ => None,
        }
    };
    for (place, class) in classes.iter().enumerate() {
        let wrong = |why: &str| format!("class '{}': {why}", class.name);
        let mut at = class.parent;
        for _ in 0..classes.len() {
            at = at.and_then(|p| classes[p].parent);
        }
        if at.is_some() {
            return Err(wrong("its parents go in a circle"));
        }
        for &method in class.methods.iter().filter(|&&m| m != NONE) {
            takes(method, place).ok_or_else(|| wrong("a method does not take its object"))?;
        }
        if let Some(check) = unchecked.invariants[place] {
            match takes(check, place) {
                Some((rest, Type::Void)) if rest.is_empty() => {}
                _ => return Err(wrong("the invariant takes only its object")),
            }
        }
        let Some(parent) = class.parent.map(|p| &classes[p]) else {
            continue;
        };
        if !class.fields.starts_with(&parent.fields) || class.methods.len() < parent.methods.len() {
            return Err(wrong("it does not have all that its parent has"));
        }
        for (&mine, &theirs) in class.methods.iter().zip(&parent.methods) {
            // What a parent can run, the child must be able to run too
            let same = theirs == NONE || (mine != NONE && takes(mine, place) == takes(theirs, place));
            if !same {
                return Err(wrong("a method differs from the parent's"));
            }
        }
    }
    Ok(())
}

// The verifier does not know the runtime library: each call of it is checked
// against the table in natives.rs
fn natives_match(f: &Function) -> Result<(), String> {
    for inst in f.blocks.iter().flat_map(|b| &b.code) {
        let Op::Native(name, args) = &inst.op else {
            continue;
        };
        let wrong = |why: &str| format!("line {}: '{name}': {why}", inst.line);
        let builtin = crate::natives::named(name).ok_or_else(|| wrong("no such method"))?;
        let types: Vec<&Type> = args.iter().map(|r| &f.regs[r.0]).collect();
        let gives = crate::natives::check(builtin, &types).map_err(wrong)?;
        let result = inst.result.map(|r| &f.regs[r.0]);
        match result {
            None if gives == Type::Void => {}
            Some(wanted) if *wanted == gives => {}
            _ => return Err(wrong("the result does not have its type")),
        }
    }
    Ok(())
}

/// The bytecode of a checked module
pub fn bytecode(checked: &Checked) -> Result<Bytecode, String> {
    let loaded = &checked.0;
    let classes = &loaded.module.classes;

    // A call through an interface names the method: each name has a number
    let mut names: HashMap<&str, usize> = HashMap::new();
    let mut named = Vec::new(); // Of each class: number of a name -> function
    for class in classes {
        let mut table = std::collections::HashMap::new();
        for &method in class.methods.iter().filter(|&&m| m != NONE) {
            let full = &loaded.module.functions[method].name;
            let short = full.rsplit_once('.').map_or(full.as_str(), |(_, short)| short);
            let next = names.len();
            table.insert(*names.entry(short).or_insert(next), method);
        }
        named.push(table);
    }
    // A name no class has can still be asked for; no object then answers
    for f in &loaded.module.functions {
        for block in &f.blocks {
            let calls = block.code.iter().filter_map(|i| match &i.op {
                Op::Call(Callee::Interface(name), _) => Some(name),
                _ => None,
            });
            let invoked = match &block.end {
                Some(Terminator::Invoke { callee: Callee::Interface(name), .. }) => Some(name),
                _ => None,
            };
            for name in calls.chain(invoked) {
                let next = names.len();
                names.entry(name).or_insert(next);
            }
        }
    }

    // For "is": which classes count as each class and each interface
    let mut sets: Vec<&str> = classes.iter().map(|c| c.name.as_str()).collect();
    for name in classes.iter().flat_map(|c| &c.interfaces) {
        if !sets.contains(&name.as_str()) {
            sets.push(name);
        }
    }
    let counts = |class: usize, name: &str| {
        let mut at = Some(class);
        while let Some(c) = at.map(|i| &classes[i]) {
            if c.name == name || c.interfaces.iter().any(|i| i == name) {
                return true;
            }
            at = c.parent;
        }
        false
    };
    let class_sets: Vec<Vec<bool>> = sets.iter()
        .map(|name| (0..classes.len()).map(|c| counts(c, name)).collect())
        .collect();

    let set = |name: &str| sets.iter().position(|s| *s == name).unwrap_or(usize::MAX);
    let method = |name: &str| names.get(name).copied();
    let tables = bytegen::Tables { classes, set: &set, method: &method };
    let mut functions = Vec::new();
    let mut marked = Vec::new(); // Where each mark is in the script's code
    for (place, (f, is_method)) in loaded.module.functions.iter().zip(&loaded.methods).enumerate()
    {
        let chunk = if place == loaded.entry && !loaded.marks.is_empty() {
            let mut script = f.clone();
            script.marks = loaded.marks.iter().map(|(block, _)| BlockId(*block)).collect();
            let (chunk, starts) = bytegen::chunk(&script, &tables)?;
            marked = starts;
            chunk
        } else {
            bytegen::chunk(f, &tables)?.0
        };
        functions.push(FunctionCode {
            name: f.name.clone(),
            arity: f.params.len(),
            is_method: *is_method,
            chunk,
        });
    }
    // What a REPL session runs: the statements from their marks, and the
    // static values with the code that first sets each
    let statements: Vec<usize> = loaded.marks.iter().zip(&marked)
        .filter(|((_, name), _)| name == "-")
        .map(|(_, at)| *at)
        .collect();
    let statics = loaded.module.statics.iter()
        .map(|(name, _)| {
            let found = loaded.marks.iter().position(|(_, marked_name)| marked_name == name);
            let range = found.and_then(|m| Some((*marked.get(m)?, *marked.get(m + 1)?)));
            let (from, to) = range.unwrap_or((0, 0));
            (name.clone(), from, to)
        })
        .collect();
    let callables = loaded.unique.iter().cloned().enumerate().collect();
    Ok(Bytecode {
        functions,
        field_counts: classes.iter().map(|c| c.fields.len()).collect(),
        vtables: classes.iter().map(|c| c.methods.clone()).collect(),
        named,
        invariants: loaded.invariants.clone(),
        entry: loaded.entry,
        tests: loaded.tests.clone(),
        statements,
        statics,
        callables,
        shapes: classes.iter()
            .map(|c| crate::heap::Shape {
                name: c.name.clone(),
                fields: c.fields.iter().map(|(name, _)| name.clone()).collect(),
                record: c.record,
            })
            .collect(),
        class_sets,
    })
}

/// What the values of a REPL session depend on: every function, class and
/// static value of the module, written so that two modules can be compared
pub fn shapes(checked: &Checked) -> Shapes {
    let loaded = &checked.0;
    let classes = &loaded.module.classes;
    let functions = loaded.module.functions.iter().zip(&loaded.unique)
        .map(|(f, name)| {
            let params: Vec<String> = f.params.iter()
                .map(|r| f.regs.get(r.0).map_or(String::new(), |t| written(t, classes)))
                .collect();
            (name.clone(), format!("({}) {}", params.join(","), written(&f.returns, classes)))
        })
        .collect();
    let classes_by_name = classes.iter()
        .map(|c| {
            let parent = c.parent.map_or("-", |p| classes[p].name.as_str());
            let fields: Vec<String> = c.fields.iter()
                .map(|(name, t)| format!("{name} {}", written(t, classes)))
                .collect();
            let shape = format!("{parent} {} {}", c.record, fields.join(","));
            (c.name.clone(), shape)
        })
        .collect();
    let statics = loaded.module.statics.iter()
        .map(|(name, t)| (name.clone(), written(t, classes)))
        .collect();
    Shapes { functions, classes: classes_by_name, statics }
}

// A type with the names of its classes, not their numbers
fn written(t: &Type, classes: &[Class]) -> String {
    let list = |items: &[Type]| {
        items.iter().map(|t| written(t, classes)).collect::<Vec<_>>().join(",")
    };
    match t {
        Type::Obj(class) => format!("obj {}", classes[*class].name),
        Type::Array(of) => format!("array {}", written(of, classes)),
        Type::Opt(of) => format!("opt {}", written(of, classes)),
        Type::Map(key, value) => format!("map {} {}", written(key, classes), written(value, classes)),
        Type::Tuple(parts) => format!("tuple ({})", list(parts)),
        Type::Fn(params, gives) => format!("fn ({}) {}", list(params), written(gives, classes)),
        other => format!("{other:?}"),
    }
}

/// The files that error reports quote. A module only names them, and it may
/// come from anywhere, so by default NONE is read. "roots" are the folders the
/// user allowed: only a ".nw" file that is really inside one of them is read
pub fn sources(checked: &Checked, roots: &[PathBuf]) -> Vec<SourceFile> {
    // Each folder as it is written, and as it really is after following links
    let roots: Vec<(PathBuf, PathBuf)> = roots.iter()
        .filter_map(|root| Some((plain(root)?, std::fs::canonicalize(root).ok()?)))
        .collect();
    checked.files().iter()
        .map(|path| {
            let source = quoted(path, &roots).unwrap_or_default();
            SourceFile { path: path.clone(), source }
        })
        .collect()
}

// The full form of a path, worked out from its text alone: "." is dropped and
// ".." takes the part before it away. Nothing on the disk is looked at
fn plain(path: &Path) -> Option<PathBuf> {
    let mut plain = PathBuf::new();
    for part in std::path::absolute(path).ok()?.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                plain.pop();
            }
            part => plain.push(part),
        }
    }
    Some(plain)
}

// The text of one file, if it may be read
fn quoted(path: &str, roots: &[(PathBuf, PathBuf)]) -> Option<String> {
    let written = plain(Path::new(path))?;
    // First by the text: a path that is outside is not even looked for, as
    // only asking about it may reach out, to a network share for example
    if !path.ends_with(".nw") || !roots.iter().any(|(root, _)| written.starts_with(root)) {
        return None;
    }
    // Then as it really is: a link inside a folder may point out of it
    let real = std::fs::canonicalize(&written).ok()?;
    if !roots.iter().any(|(_, root)| real.starts_with(root)) {
        return None;
    }
    let found = std::fs::metadata(&real).ok()?;
    if real.extension()? != "nw" || !found.is_file() || found.len() > MAX_SOURCE {
        return None;
    }
    std::fs::read_to_string(real).ok()
}

fn field<'a>(fields: &[&'a str], place: usize) -> Result<&'a str, String> {
    fields.get(place).copied().ok_or_else(|| "a field is missing".to_string())
}

fn number_of(fields: &[&str], place: usize) -> Result<usize, String> {
    let text = field(fields, place)?;
    text.parse().map_err(|_| format!("'{text}' is not a number"))
}

fn reg(fields: &[&str], place: usize) -> Result<Reg, String> {
    number_of(fields, place).map(Reg)
}

fn regs(fields: &[&str], from: usize) -> Result<Vec<Reg>, String> {
    (from..fields.len()).map(|i| reg(fields, i)).collect()
}

// "function name params returns"
fn function(fields: &[&str], names: &Names) -> Result<Draft, String> {
    let mut function = Function::new(field(fields, 1)?, &[], kind(field(fields, 3)?, names)?);
    // The types come in the "regs" line; the parameters are the first of them
    // Captured variables of a lambda are parameters too, hence the larger limit
    let count = number_of(fields, 2)?;
    if count > 4 * MAX_PARTS {
        return Err("too many parameters".into());
    }
    function.params = (0..count).map(Reg).collect();
    function.blocks.clear();
    // Invariants treat a call between methods of one object as being inside it
    let method = fields.get(4) == Some(&"method");
    Ok(Draft { function, method, calls: Vec::new(), shown: None, marks: Vec::new() })
}

// The block that catches, if one of this function does
fn catcher(fields: &[&str], at: usize) -> Result<Option<BlockId>, String> {
    match field(fields, at)? {
        "-" => Ok(None),
        _ => Ok(Some(BlockId(number_of(fields, at)?))),
    }
}

// A line that belongs to the function being read
fn inside(draft: &mut Draft, fields: &[&str], names: &Names) -> Result<(), String> {
    let f = &mut draft.function;
    match fields[0] {
        "shown" => {
            let name = field(fields, 1)?;
            if name.chars().any(char::is_control) {
                return Err("a control character in a function name".into());
            }
            draft.shown = Some(name.to_string());
        }
        "mark" => {
            let block = number_of(fields, 1)?;
            // They come after the blocks, in the order of the program
            let after = draft.marks.last().map_or(true, |(last, _)| *last < block);
            if block >= f.blocks.len() || !after {
                return Err("a mark is out of place".into());
            }
            draft.marks.push((block, field(fields, 2)?.to_string()));
        }
        "regs" => {
            for text in &fields[1..] {
                if f.regs.len() >= MAX_REGISTERS {
                    return Err("too many registers".into());
                }
                f.regs.push(kind(text, names)?);
            }
            if f.params.len() > f.regs.len() {
                return Err("more parameters than registers".into());
            }
        }
        "local" if f.locals.len() < MAX_REGISTERS => {
            f.locals.push((field(fields, 1)?.to_string(), kind(field(fields, 2)?, names)?))
        }
        "block" if f.blocks.len() < MAX_BLOCKS => f.blocks.push(Block::default()),
        "local" | "block" => return Err("too many locals or blocks".into()),
        "i" => {
            // "i line target operation arguments..."
            let line = number_of(fields, 1)?;
            let result = match field(fields, 2)? {
                "-" => None,
                _ => Some(reg(fields, 2)?),
            };
            let block = f.blocks.len().checked_sub(1).ok_or("no block yet")?;
            let target = result.and_then(|r| f.regs.get(r.0).cloned());
            let (op, called) = operation(&fields[3..], target, names)?;
            if let Op::Load(l) | Op::Store(l, _) | Op::Clear(l) = op {
                if l >= f.locals.len() {
                    return Err(format!("there is no local {l}"));
                }
            }
            if let Some(name) = called {
                draft.calls.push((block, f.blocks[block].code.len(), name));
            }
            f.blocks[block].code.push(Inst { result, op, line });
        }
        "end" => {
            // "end line kind arguments..."
            let line = number_of(fields, 1)?;
            if f.blocks.is_empty() {
                return Err("no block yet".into());
            }
            let end = match field(fields, 2)? {
                "jump" => Terminator::Jump(BlockId(number_of(fields, 3)?)),
                "branch" => Terminator::Branch(
                    reg(fields, 3)?,
                    BlockId(number_of(fields, 4)?),
                    BlockId(number_of(fields, 5)?),
                ),
                "ret" => Terminator::Return(match field(fields, 3)? {
                    "-" => None,
                    _ => Some(reg(fields, 3)?),
                }),
                "missingreturn" => Terminator::MissingReturn,
                "throw" => Terminator::Throw(reg(fields, 3)?, catcher(fields, 4)?),
                "rethrow" => Terminator::Rethrow(reg(fields, 3)?, catcher(fields, 4)?),
                // "invoke result called ok failed arguments..."
                "invoke" => {
                    let result = match field(fields, 3)? {
                        "-" => None,
                        _ => Some(reg(fields, 3)?),
                    };
                    let args = regs(fields, 7)?;
                    let called = field(fields, 4)?;
                    let first = || match args.is_empty() {
                        true => Err("a method needs an object".to_string()),
                        false => Ok(()),
                    };
                    let callee = if let Some(rest) = called.strip_prefix("virtual ") {
                        first()?;
                        let (class, place) = rest.rsplit_once(" #").ok_or("no method number")?;
                        let place = place.parse().map_err(|_| "no method number")?;
                        Callee::Virtual(names.class(class)?, place)
                    } else if let Some(method) = called.strip_prefix("interface ") {
                        first()?;
                        Callee::Interface(method.to_string())
                    } else {
                        // The number of the function is found when all are read
                        draft.calls.push((f.blocks.len() - 1, TERMINATOR, called.to_string()));
                        Callee::Function(0)
                    };
                    Terminator::Invoke {
                        result,
                        callee,
                        args,
                        ok: BlockId(number_of(fields, 5)?),
                        error: BlockId(number_of(fields, 6)?),
                    }
                }
                other => return Err(format!("unknown ending '{other}'")),
            };
            let block = f.blocks.last_mut().ok_or("no block yet")?;
            block.line = line;
            block.end = Some(end);
        }
        other => return Err(format!("unknown line '{other}'")),
    }
    Ok(())
}

// The operation and its arguments; a call also gives the name it calls
fn operation(
    a: &[&str], target: Option<Type>, names: &Names,
) -> Result<(Op, Option<String>), String> {
    let nowhere = Reg(0);
    let op = match field(a, 0)? {
        "const" => Op::Const(constant(field(a, 1)?, field(a, 2)?)?),
        "load" => Op::Load(number_of(a, 1)?),
        "store" => Op::Store(number_of(a, 1)?, reg(a, 2)?),
        "clear" => Op::Clear(number_of(a, 1)?),
        "binary" => binary(field(a, 1)?, reg(a, 2)?, reg(a, 3)?)?,
        "unary" => {
            let which = match field(a, 1)? {
                "neg" => UnOp::Neg,
                "not" => UnOp::Not,
                "bitnot" => UnOp::BitNot,
                other => return Err(format!("unknown operation '{other}'")),
            };
            Op::Unary(which, reg(a, 2)?)
        }
        "convert" => Op::Convert(reg(a, 1)?),
        "astext" => Op::ToString(reg(a, 1)?),
        "newlist" => Op::NewList(regs(a, 1)?),
        "newarray" => Op::NewArray(regs(a, 1)?),
        // An array of a sized type. The VM keeps every item as it is, so only
        // the name is checked: the layout matters to built programs
        "newpacked" => {
            let element = a.get(1).copied().unwrap_or("");
            if !SIZED.contains(&element) {
                return Err(format!("unknown sized type '{element}'"));
            }
            Op::NewArray(regs(a, 2)?)
        }
        "newtuple" => {
            let items = regs(a, 1)?;
            if items.len() > MAX_PARTS {
                return Err("too many places in a tuple".into());
            }
            Op::NewTuple(items)
        }
        "newmap" => {
            let all = regs(a, 1)?;
            Op::NewMap(all.chunks_exact(2).map(|p| (p[0], p[1])).collect())
        }
        "fit" => {
            let name = field(a, 1)?;
            let limit = Limit::named(name).ok_or_else(|| format!("unknown limit '{name}'"))?;
            Op::Fit(limit, reg(a, 2)?)
        }
        "concat" => Op::Concat(regs(a, 1)?),
        "call" => {
            let op = Op::Call(Callee::Function(0), regs(a, 2)?);
            return Ok((op, Some(field(a, 1)?.to_string())));
        }
        "closure" => {
            let op = Op::Closure(0, regs(a, 2)?);
            return Ok((op, Some(field(a, 1)?.to_string())));
        }
        "callvalue" => Op::Call(Callee::Value(reg(a, 1)?), regs(a, 2)?),
        // What "main" is given is a native in the compiler in Nawa
        "native" if field(a, 1)? == "args" => Op::Args,
        "native" => Op::Native(field(a, 1)?.to_string(), regs(a, 2)?),
        "index" => Op::Index(reg(a, 1)?, reg(a, 2)?),
        "setindex" => Op::SetIndex(reg(a, 1)?, reg(a, 2)?, reg(a, 3)?),
        "slice" => Op::Slice(reg(a, 1)?, reg(a, 2)?, reg(a, 3)?, field(a, 4)? == "true"),
        "length" => Op::Len(reg(a, 1)?),
        "wrap" => Op::Wrap(reg(a, 1)?),
        "unwrap" => Op::Unwrap(reg(a, 1)?),
        "nothing" => {
            // "null" of "T?": the constant holds the T
            match kind(field(a, 1)?, names)? {
                Type::Opt(inner) => Op::Const(Const::Null(*inner)),
                _ => match target {
                    Some(Type::Opt(inner)) => Op::Const(Const::Null(*inner)),
                    _ => return Err("'null' of a type that is not optional".into()),
                },
            }
        }
        "tupleget" => Op::TupleGet(reg(a, 1)?, number_of(a, 2)?),
        "check" => {
            let which = match field(a, 1)? {
                "require" => Check::Require,
                "ensure" => Check::Ensure,
                "invariant" => Check::Invariant,
                "assert" => Check::Assert,
                "step" => Check::Step,
                other => return Err(format!("unknown check '{other}'")),
            };
            Op::Check(which, reg(a, 2).unwrap_or(nowhere))
        }
        "new" => Op::New(names.class(field(a, 1)?)?),
        "getfield" => Op::GetField(reg(a, 1)?, number_of(a, 2)?),
        "setfield" => Op::SetField(reg(a, 1)?, number_of(a, 2)?, reg(a, 3)?),
        "virtual" => {
            let class = names.class(field(a, 1)?)?;
            let args = regs(a, 3)?;
            if args.is_empty() {
                return Err("a method needs an object".into());
            }
            Op::Call(Callee::Virtual(class, number_of(a, 2)?), args)
        }
        "interface" => {
            let args = regs(a, 2)?;
            if args.is_empty() {
                return Err("a method needs an object".into());
            }
            Op::Call(Callee::Interface(field(a, 1)?.to_string()), args)
        }
        "isa" => Op::Is(reg(a, 1)?, kind(field(a, 2)?, names)?),
        "checkinvariant" => Op::CheckInvariant,
        "caught" => Op::Caught,
        "loadstatic" => Op::LoadStatic(names.a_static(field(a, 1)?)?),
        "storestatic" => Op::StoreStatic(names.a_static(field(a, 1)?)?, reg(a, 2)?),
        "holdtrace" => Op::HoldTrace,
        "restoretrace" => Op::RestoreTrace,
        "checkequal" => Op::CheckEqual(reg(a, 1)?, reg(a, 2)?),
        other => return Err(format!("unknown operation '{other}'")),
    };
    Ok((op, None))
}

fn binary(name: &str, a: Reg, b: Reg) -> Result<Op, String> {
    use BinOp::*;
    let compare = |which| Ok(Op::Compare(which, a, b));
    let which = match name {
        "eq" => return compare(CmpOp::Eq),
        "ne" => return compare(CmpOp::Ne),
        "lt" => return compare(CmpOp::Lt),
        "le" => return compare(CmpOp::Le),
        "gt" => return compare(CmpOp::Gt),
        "ge" => return compare(CmpOp::Ge),
        "add" => Add,
        "sub" => Sub,
        "mul" => Mul,
        "div" => Div,
        "rem" => Rem,
        "pow" => Pow,
        "bitand" => BitAnd,
        "bitor" => BitOr,
        "bitxor" => BitXor,
        "shl" => Shl,
        "shr" => Shr,
        other => return Err(format!("unknown operation '{other}'")),
    };
    Ok(Op::Binary(which, a, b))
}

// A constant, written as NIR writes it
fn constant(kind: &str, written: &str) -> Result<Const, String> {
    let bad = || format!("'{written}' is not a {kind}");
    Ok(match kind {
        "i64" => Const::Int(written.parse().map_err(|_| bad())?),
        "u64" => Const::UInt(written.parse().map_err(|_| bad())?),
        "f64" | "f32" => Const::Float(written.parse().map_err(|_| bad())?),
        "bool" => Const::Bool(written == "true"),
        "str" => Const::Str(unquoted(written).ok_or_else(bad)?),
        "char" => Const::Char(unquoted(written).and_then(|s| s.chars().next()).ok_or_else(bad)?),
        "dec" => Const::Dec(written.to_string()),
        _ => return Err(bad()),
    })
}

// Takes back the quotes and escapes of a text ("quoted" in selfhost/Lower.nw)
fn unquoted(written: &str) -> Option<String> {
    let mut chars = written.get(1..written.len().checked_sub(1)?)?.chars();
    let mut made = String::new();
    while let Some(c) = chars.next() {
        if c != '\\' {
            made.push(c);
            continue;
        }
        made.push(match chars.next()? {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            '0' => '\0',
            'u' => {
                if chars.next()? != '{' {
                    return None;
                }
                let digits: String = chars.by_ref().take_while(|c| *c != '}').collect();
                char::from_u32(u32::from_str_radix(&digits, 16).ok()?)?
            }
            other => other,
        });
    }
    Some(made)
}

// A type, written as NIR writes it: "array str", "map str i64", "opt i64"
// The names that types may use: all are declared before the first type
#[derive(Default)]
struct Names {
    classes: Vec<String>, // Their places are their numbers
    interfaces: Vec<String>,
    statics: Vec<(String, Type)>, // Their places are their numbers
}

impl Names {
    fn a_static(&self, name: &str) -> Result<usize, String> {
        self.statics.iter().position(|(s, _)| s == name).ok_or_else(|| format!("no static '{name}'"))
    }

    fn class(&self, name: &str) -> Result<usize, String> {
        self.classes.iter().position(|c| c == name).ok_or_else(|| format!("no class '{name}'"))
    }
}

// The longest declared name at the front of "rest": a name may hold spaces
// ("Store of Account"), so it is not found by looking for the next one
fn named<'a>(rest: &str, names: &'a [String]) -> Option<(usize, &'a str)> {
    names.iter().enumerate()
        .filter(|(_, name)| {
            rest.strip_prefix(name.as_str())
                .is_some_and(|after| after.is_empty() || after.starts_with([' ', ',', ')']))
        })
        .max_by_key(|(_, name)| name.len())
        .map(|(place, name)| (place, name.as_str()))
}

fn kind(text: &str, names: &Names) -> Result<Type, String> {
    let mut rest = text;
    // Types are copied while they are checked, so each one is kept small
    let mut parts = 0;
    let found = one_kind(&mut rest, 0, &mut parts, names)?;
    match rest.is_empty() {
        true => Ok(found),
        false => Err(format!("unknown type '{text}'")),
    }
}

// "(A, B)": the types of a tuple or the parameters of a function value
fn kinds(
    rest: &mut &str, depth: usize, parts: &mut usize, names: &Names,
) -> Result<Vec<Type>, String> {
    let bad = || "a wrong list of types".to_string();
    *rest = rest.strip_prefix(" (").ok_or_else(bad)?;
    let mut found = Vec::new();
    loop {
        if let Some(after) = rest.strip_prefix(')') {
            *rest = after;
            return Ok(found);
        }
        if !found.is_empty() {
            *rest = rest.strip_prefix(", ").ok_or_else(bad)?;
        }
        found.push(one_kind(rest, depth + 1, parts, names)?);
    }
}

// Reads one type off the front of "rest"
fn one_kind(
    rest: &mut &str, depth: usize, parts: &mut usize, names: &Names,
) -> Result<Type, String> {
    let all = *rest;
    let unknown = || format!("unknown type '{all}'");
    *parts += 1;
    if depth > 64 || *parts > MAX_PARTS {
        return Err(unknown());
    }
    let end = rest.find([' ', ',', ')']).unwrap_or(rest.len());
    let word = &rest[..end];
    *rest = &rest[end..];
    let next = |rest: &mut &str, parts: &mut usize| {
        *rest = rest.strip_prefix(' ').ok_or_else(unknown)?;
        one_kind(rest, depth + 1, parts, names)
    };
    Ok(match word {
        "void" => Type::Void,
        "i64" => Type::I64,
        "u64" => Type::U64,
        "f64" => Type::F64,
        "f32" => Type::F32,
        "bool" => Type::Bool,
        "char" => Type::Char,
        "dec" => Type::Dec,
        "str" => Type::Str,
        "list" => Type::List,
        "any" => Type::Any,
        "array" => Type::Array(Box::new(next(rest, parts)?)),
        "opt" => Type::Opt(Box::new(next(rest, parts)?)),
        "map" => {
            let key = next(rest, parts)?;
            Type::Map(Box::new(key), Box::new(next(rest, parts)?))
        }
        "tuple" => Type::Tuple(kinds(rest, depth, parts, names)?),
        "fn" => {
            let params = kinds(rest, depth, parts, names)?;
            *rest = rest.strip_prefix(" ->").ok_or_else(unknown)?;
            Type::Fn(params, Box::new(next(rest, parts)?))
        }
        "obj" | "iface" => {
            let all = rest.strip_prefix(' ').ok_or_else(unknown)?;
            let declared = if word == "obj" { &names.classes } else { &names.interfaces };
            let (place, name) = named(all, declared).ok_or_else(unknown)?;
            *rest = &all[name.len()..];
            match word {
                "obj" => Type::Obj(place),
                _ => Type::Iface(name.to_string()),
            }
        }
        _ => return Err(unknown()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMALL: &str = "nawa-module\t5\nfunction\t@script\t0\tvoid\nblock\nend\t1\tret\t-\nend-module\t1\n";

    #[test]
    fn a_small_module_is_read() {
        let checked = check(read(SMALL).unwrap()).unwrap();
        assert!(bytecode(&checked).is_ok());
    }

    #[test]
    fn a_wrong_module_is_refused_and_never_panics() {
        for (text, said) in [
            ("hello", "not a Nawa module"),
            ("nawa-module\t9\n", "version 9 is not supported"),
            ("nawa-module\t5\n", "cut short"),
            ("nawa-module\t5\nend-module\t0\n", "no '@script'"),
        ] {
            let error = read(text).err().unwrap();
            assert!(error.contains(said), "{text:?}: {error}");
        }
        // Numbers that point nowhere are caught before the bytecode is made
        for wrong in [
            "end\t1\tjump\t7",
            "end\t1\tret\t3",
            "i\t1\t-\tload\t4\nend\t1\tret\t-",
            "i\t1\t-\tcall\tmissing\nend\t1\tret\t-",
            "i\t1\t0\tconst\ti64\t1\nend\t1\tret\t-",
        ] {
            let text = SMALL.replace("end\t1\tret\t-", wrong);
            let refused = read(&text).and_then(check);
            assert!(refused.is_err(), "{wrong}");
        }
    }

    // The script of a module with these registers and one instruction
    fn one(regs: &str, inst: &str) -> Result<Checked, String> {
        let body = format!("regs{regs}\nblock\n{inst}\nend\t1\tret\t-");
        read(&SMALL.replace("block\nend\t1\tret\t-", &body)).and_then(check)
    }

    #[test]
    fn a_call_of_the_runtime_must_match_what_it_takes() {
        let text = "i\t1\t0\tconst\tstr\t\"a\"\n";
        assert!(one("\tstr", &format!("{text}i\t1\t-\tnative\tConsole.writeLine\t0")).is_ok());
        for (call, said) in [
            ("-\tnative\tConsole.writeLine", "wrong arguments"),
            ("-\tnative\tMath.sqrt\t0", "wrong arguments"),
            ("-\tnative\tArray.add\t0\t0", "wrong arguments"),
            ("-\tnative\tString.trim\t0", "result"),
            ("-\tnative\tNo.such", "no such method"),
        ] {
            let error = one("\tstr", &format!("{text}i\t1\t{call}")).err().unwrap();
            assert!(error.contains(said), "{call}: {error}");
        }
    }

    #[test]
    fn types_of_tuples_and_functions_are_read() {
        let none = Names::default();
        assert_eq!(kind("tuple (i64, str)", &none), Ok(Type::Tuple(vec![Type::I64, Type::Str])));
        assert_eq!(kind("fn () -> void", &none), Ok(Type::Fn(vec![], Box::new(Type::Void))));
        assert!(kind("array fn (i64, opt tuple (str, str)) -> bool", &none).is_ok());
        for wrong in ["tuple", "tuple (", "tuple (i64,str)", "fn (i64)", "tuple (i64, )"] {
            assert!(kind(wrong, &none).is_err(), "{wrong}");
        }
        let huge = format!("tuple ({}i64)", "i64, ".repeat(MAX_PARTS));
        assert!(kind(&huge, &none).is_err());
    }

    #[test]
    fn a_name_in_a_type_may_hold_spaces() {
        let names = Names { classes: vec!["Set".into(), "Set of String".into()], ..Names::default() };
        let map = Type::Map(Box::new(Type::Obj(1)), Box::new(Type::Obj(0)));
        assert_eq!(kind("map obj Set of String obj Set", &names), Ok(map));
        assert!(kind("obj Settings", &names).is_err());
    }

    #[test]
    fn a_class_must_have_what_its_parent_has() {
        let classes = "class\tA\t-\tfalse\nclass\tB\tA\tfalse\nin\tA\nfield\tx\ti64\n";
        let text = SMALL.replace("function", &format!("{classes}function"));
        let error = read(&text).and_then(check).err().unwrap();
        assert!(error.contains("all that its parent has"), "{error}");
        let circle = SMALL.replace("function", "class\tA\tA\tfalse\nfunction");
        assert!(read(&circle).and_then(check).err().unwrap().contains("circle"));
    }

    #[test]
    fn an_interface_that_no_class_meets_is_not_a_crash() {
        let text = SMALL.replace("function", "iface\tI\nfunction").replace("block\n",
            "regs\topt any\tbool\nblock\ni\t1\t0\tnothing\topt any\ni\t1\t1\tisa\t0\tiface I\n");
        let code = bytecode(&check(read(&text).unwrap()).unwrap()).unwrap();
        let ran = crate::vm::run(&code, &[], &mut std::io::empty(), &mut std::io::sink());
        assert_eq!(ran, Ok(()));
    }

    #[test]
    fn what_is_too_large_is_refused() {
        let regs = "\ti64".repeat(MAX_REGISTERS + 1);
        assert!(one(&regs, "").err().unwrap().contains("too many registers"));
        let many = "block\n".repeat(MAX_BLOCKS + 1);
        let text = SMALL.replace("block\n", &many);
        assert!(read(&text).err().unwrap().contains("too many locals or blocks"));
    }

    #[test]
    fn only_allowed_nawa_files_are_quoted() {
        let base = std::env::temp_dir().join(format!("nawa-sources-{}", std::process::id()));
        let inside = base.join("project");
        std::fs::create_dir_all(&inside).unwrap();
        std::fs::write(inside.join("main.nw"), "inside").unwrap();
        std::fs::write(inside.join("notes.txt"), "not Nawa").unwrap();
        std::fs::write(base.join("secret.nw"), "outside").unwrap();
        let quoted = |name: &str, roots: &[PathBuf]| {
            let path = format!("{}/{name}", inside.display());
            let line = format!("file\t{path}\nfunction");
            let checked = check(read(&SMALL.replace("function", &line)).unwrap()).unwrap();
            sources(&checked, roots).remove(0).source
        };
        let allowed = [inside.clone()];
        assert_eq!(quoted("main.nw", &allowed), "inside");
        // Nothing is read unless a folder was allowed
        assert_eq!(quoted("main.nw", &[]), "");
        assert_eq!(quoted("notes.txt", &allowed), "");
        assert_eq!(quoted("../secret.nw", &allowed), "");
        assert_eq!(quoted("missing.nw", &allowed), "");
        // A link that leads out of the folder is not followed
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(base.join("secret.nw"), inside.join("link.nw")).unwrap();
            assert_eq!(quoted("link.nw", &allowed), "");
        }
        let _ = std::fs::remove_dir_all(base);
    }

    // A name of a file is printed in reports: it may not steer the terminal
    #[test]
    fn a_file_name_holds_no_control_characters() {
        let text = SMALL.replace("function", "file\ta\u{1b}[2J.nw\nfunction");
        assert!(read(&text).err().unwrap().contains("control character"));
    }
}
