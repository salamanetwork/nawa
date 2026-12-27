// A program may be split over several files. "import shop.Order;" loads
// shop/Order.nw from the folder of the main file. Every file is loaded once,
// and all declarations share one set of names.
use crate::ast::{Function, Param, Program, Type};
use crate::lexer::Lexer;
use crate::namespaces::{self, Module};
use crate::parser::Parser;

pub use crate::sources::{SourceFile, STRIDE};
use std::collections::HashMap;
/// File numbers from here on belong to the standard library
pub const LIBRARY: usize = 4_000;

// The standard library is inside the program, so there is one file to copy
const STANDARD: [(&str, &str); 19] = [
    ("Nawa.Core", include_str!("../lib/Nawa/Core.nw")),
    ("Nawa.IO", include_str!("../lib/Nawa/IO.nw")),
    ("Nawa.Math", include_str!("../lib/Nawa/Math.nw")),
    ("Nawa.File", include_str!("../lib/Nawa/File.nw")),
    ("Nawa.Text", include_str!("../lib/Nawa/Text.nw")),
    ("Nawa.Decimal", include_str!("../lib/Nawa/Decimal.nw")),
    ("Nawa.Set", include_str!("../lib/Nawa/Set.nw")),
    ("Nawa.Types", include_str!("../lib/Nawa/Types.nw")),
    ("Nawa.Memory", include_str!("../lib/Nawa/Memory.nw")),
    ("Nawa.Result", include_str!("../lib/Nawa/Result.nw")),
    ("Nawa.Process", include_str!("../lib/Nawa/Process.nw")),
    ("Nawa.Path", include_str!("../lib/Nawa/Path.nw")),
    ("Nawa.Directory", include_str!("../lib/Nawa/Directory.nw")),
    ("Nawa.Env", include_str!("../lib/Nawa/Env.nw")),
    ("Nawa.Time", include_str!("../lib/Nawa/Time.nw")),
    ("Nawa.Random", include_str!("../lib/Nawa/Random.nw")),
    ("Nawa.Json", include_str!("../lib/Nawa/Json.nw")),
    ("Nawa.Event", include_str!("../lib/Nawa/Event.nw")),
    ("Nawa.Tasks", include_str!("../lib/Nawa/Tasks.nw")),
];

/// The module a line of the standard library is in
pub fn library_name(line: usize) -> Option<&'static str> {
    (line / STRIDE).checked_sub(LIBRARY).and_then(|n| crate::sources::MODULES.get(n)).copied()
}

// Modules added after 0.3: a program's own type of the same name wins
const NEWER: [&str; 14] = [
    "Nawa.Process", "Nawa.Text", "Nawa.Decimal", "Nawa.Set", "Nawa.Memory", "Nawa.Result", "Nawa.Path",
    "Nawa.Directory", "Nawa.Env", "Nawa.Time", "Nawa.Random", "Nawa.Json", "Nawa.Event", "Nawa.Tasks",
];

/// `read` gets a relative path such as "shop/Order.nw" and returns the text.
/// `files` receives every file read, so that errors can show their code.
pub fn load(
    path: &str,
    source: &str,
    read: &dyn Fn(&str) -> Result<SourceFile, String>,
    files: &mut Vec<SourceFile>,
) -> Result<Program, String> {
    files.push(SourceFile { path: path.into(), source: source.into() });
    let mut program = Program::default();
    let mut own = parse(source, 0)?;
    script(&mut own)?;
    let parts = vec![(None, own)];
    combine(&mut program, parts, read, files)?;
    link(&mut program).map_err(|(line, message)| format!("{line}:1: {message}"))?;
    Ok(program)
}

// Statements written outside any function are the body of "main"
fn script(part: &mut Program) -> Result<(), String> {
    let Some(first) = part.statements.first() else {
        return Ok(());
    };
    let line = first.line;
    if part.functions.iter().any(|f| f.name == "main") {
        return Err(format!("line {line}: with a 'main', statements must be inside a function"));
    }
    let named = |name: &str| Type { name: name.into(), of: None, nullable: false, items: Vec::new() };
    let mut texts = named("Array");
    texts.of = Some(Box::new(named("String")));
    part.functions.push(Function {
        name: "main".into(),
        params: vec![Param { name: "args".into(), ty: texts, default: None, rest: false }],
        returns: named("Void"),
        contracts: Vec::new(),
        body: std::mem::take(&mut part.statements),
        line,
        native: false,
        generics: Vec::new(),
        throws: true,
        errors: Vec::new(), bounds: Vec::new(),
    });
    Ok(())
}

type Imports = Vec<(String, Option<String>)>; // (module, the name after "as")

// Reads every file that "parts" import, then puts them all into "program"
fn combine(
    program: &mut Program,
    mut parts: Vec<(Option<String>, Program)>,
    read: &dyn Fn(&str) -> Result<SourceFile, String>,
    files: &mut Vec<SourceFile>,
) -> Result<(), String> {
    let mut imports: Vec<Imports> = Vec::new();
    let mut modules: HashMap<String, Module> = HashMap::new();
    let mut next = 0;
    while next < parts.len() {
        let mut wanted = Imports::new();
        for written in std::mem::take(&mut parts[next].1.imports) {
            // The standard modules are added by "link"
            if written.starts_with("Nawa.") {
                program.imports.push(written);
                continue;
            }
            let (module, alias) = match written.split_once('=') {
                Some((m, a)) => (m.to_string(), Some(a.to_string())),
                None => (written, None),
            };
            if !modules.contains_key(&module) {
                let part = import(&module, read, files)?;
                let info = Module { names: namespaces::declared(&part), apart: true };
                modules.insert(module.clone(), info);
                parts.push((Some(module.clone()), part));
            }
            if alias.is_none() {
                modules.get_mut(&module).unwrap().apart = false;
            }
            wanted.push((module, alias));
        }
        imports.push(wanted);
        next += 1;
    }
    for ((module, mut part), wanted) in parts.into_iter().zip(imports) {
        namespaces::resolve(&mut part, module.as_deref(), &wanted, &modules)
            .map_err(|(line, message)| format!("{line}:1: {message}"))?;
        append(program, part);
    }
    Ok(())
}

/// The inputs of a REPL session, in order. Files that an input imports are
/// numbered right after it, so earlier lines keep their numbers.
pub fn load_session(
    inputs: &[String],
    read: &dyn Fn(&str) -> Result<SourceFile, String>,
    files: &mut Vec<SourceFile>,
) -> Result<Program, String> {
    let mut program = Program::default();
    // A session may use the whole standard library without asking
    program.imports = STANDARD.iter().map(|(name, _)| name.to_string()).collect();
    let mut parts = Vec::new();
    for input in inputs {
        let number = files.len();
        files.push(SourceFile { path: "input".into(), source: input.clone() });
        parts.push((None, parse(input, number)?));
    }
    combine(&mut program, parts, read, files)?;
    link(&mut program).map_err(|(line, message)| format!("{line}:1: {message}"))?;
    Ok(program)
}

// Adds one file's declarations and statements
fn append(program: &mut Program, mut part: Program) {
    program.functions.append(&mut part.functions);
    program.classes.append(&mut part.classes);
    program.interfaces.append(&mut part.interfaces);
    program.enums.append(&mut part.enums);
    program.consts.append(&mut part.consts);
        program.aliases.append(&mut part.aliases);
    program.macros.append(&mut part.macros);
    program.extensions.append(&mut part.extensions);
    program.tests.append(&mut part.tests);
    program.statements.append(&mut part.statements);
}

// Loads "a.b" from a/b.nw, which may hold declarations only
fn import(
    module: &str,
    read: &dyn Fn(&str) -> Result<SourceFile, String>,
    files: &mut Vec<SourceFile>,
) -> Result<Program, String> {
    let name = format!("{}.nw", module.replace('.', "/"));
    let file = read(&name).map_err(|e| format!("cannot load module '{module}': {e}"))?;
    // Listed before it is read, so that a mistake in it can be shown
    let number = files.len();
    files.push(file);
    let part = parse(files[number].source.trim_start_matches('\u{feff}'), number)?;
    if let Some(statement) = part.statements.first() {
        return Err(format!("line {}: statements must be inside a function", statement.line));
    }
    Ok(part)
}

/// Adds the standard library the program asks for, then expands the macros
pub fn link(program: &mut Program) -> Result<(), (usize, String)> {
    let imports = std::mem::take(&mut program.imports);
    if let Some(other) = imports.iter().find(|i| !STANDARD.iter().any(|(n, _)| n == i)) {
        return Err((1, format!("unknown module '{other}'")));
    }
    let own: Vec<String> = program.classes.iter().map(|c| c.name.clone())
        .chain(program.interfaces.iter().map(|i| i.name.clone()))
        .chain(program.enums.iter().map(|e| e.name.clone()))
        .collect();
    let functions: Vec<String> = program.functions.iter().map(|f| f.name.clone()).collect();
    for (number, (name, source)) in STANDARD.iter().enumerate() {
        // Core is always there, and so is what the built-in Decimal can do
        if number > 0 && !["Nawa.Decimal", "Nawa.Set", "Nawa.Memory", "Nawa.Result", "Nawa.Tasks"].contains(name) && !imports.iter().any(|i| i == name) {
            continue;
        }
        let mut part = parse(source, LIBRARY + number).map_err(|e| (1, e))?;
        // A newer module never takes a name the program already uses
        if NEWER.contains(name) {
            // "Result.Ok" goes with "Result"
            part.classes.retain(|c| !own.iter().any(|o| c.name.split('.').next() == Some(o)));
            part.interfaces.retain(|i| !own.contains(&i.name));
            part.extensions.retain(|e| {
                !own.contains(&e.target.of.as_ref().map_or(&e.target, |t| t).name)
            });
        }
        // "startJob" makes a "Task": a program with its own goes without both
        let own_task = own.iter().any(|o| o == "Task") || functions.iter().any(|f| f == "startJob");
        if *name == "Nawa.Tasks" && own_task {
            part.classes.retain(|c| c.name != "Task");
            part.functions.clear();
        }
        program.classes.append(&mut part.classes);
        program.interfaces.append(&mut part.interfaces);
        part.functions.retain(|f| !functions.contains(&f.name) && !own.contains(&f.name));
        program.functions.append(&mut part.functions);
        program.macros.append(&mut part.macros);
        program.extensions.append(&mut part.extensions);
    }
    crate::expand::expand(program)?;
    crate::types::rename(program, imports.iter().any(|i| i == "Nawa.Types"))?;
    crate::generics::expand(program)?;
    crate::desugar::desugar(program)
}

fn parse(source: &str, file: usize) -> Result<Program, String> {
    let tokens = Lexer::new(source)
        .at_line(file * STRIDE + 1)
        .tokenize()
        .map_err(|e| format!("{}:{}: {}", e.line, e.column, e.message))?;
    Parser::new(tokens)
        .parse_file()
        .map_err(|e| format!("{}:{}: {}", e.line, e.column, e.message))
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_runtime_knows_the_modules() {
        let here: Vec<&str> = super::STANDARD.iter().map(|(name, _)| *name).collect();
        assert_eq!(here, crate::sources::MODULES);
    }
}
