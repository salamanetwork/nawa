// A program may be split over several files. "import shop.Order;" loads
// shop/Order.nw from the folder of the main file. Every file is loaded once,
// and all declarations share one set of names.
use crate::ast::Program;
use crate::lexer::Lexer;
use crate::parser::Parser;

pub use crate::sources::{SourceFile, STRIDE};
/// File numbers from here on belong to the standard library
pub const LIBRARY: usize = 4_000;

// The standard library is inside the program, so there is one file to copy
const STANDARD: [(&str, &str); 10] = [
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
];

/// The module a line of the standard library is in
pub fn library_name(line: usize) -> Option<&'static str> {
    (line / STRIDE).checked_sub(LIBRARY).and_then(|n| STANDARD.get(n)).map(|(name, _)| *name)
}

// Modules added after 0.3: a program's own type of the same name wins
const NEWER: [&str; 5] = ["Nawa.Text", "Nawa.Decimal", "Nawa.Set", "Nawa.Memory", "Nawa.Result"];

/// `read` gets a relative path such as "shop/Order.nw" and returns the text.
/// `files` receives every file read, so that errors can show their code.
pub fn load(
    path: &str,
    source: &str,
    read: &dyn Fn(&str) -> Result<SourceFile, String>,
    files: &mut Vec<SourceFile>,
) -> Result<Program, String> {
    files.push(SourceFile { path: path.into(), source: source.into() });
    let mut program = parse(source, 0)?;
    let mut wanted = std::mem::take(&mut program.imports);
    let mut seen: Vec<String> = Vec::new();
    let mut next = 0;
    while next < wanted.len() {
        let module = wanted[next].clone();
        next += 1;
        if seen.contains(&module) {
            continue;
        }
        seen.push(module.clone());
        // The standard modules are added by "link"
        if module.starts_with("Nawa.") {
            program.imports.push(module);
            continue;
        }
        wanted.append(&mut import(&module, &mut program, read, files)?);
    }
    link(&mut program).map_err(|(line, message)| format!("{line}:1: {message}"))?;
    Ok(program)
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
    let mut seen: Vec<String> = Vec::new();
    for input in inputs {
        let number = files.len();
        files.push(SourceFile { path: "input".into(), source: input.clone() });
        let mut wanted = append(&mut program, parse(input, number)?);
        while let Some(module) = wanted.pop() {
            if module.starts_with("Nawa.") {
                program.imports.push(module);
            } else if !seen.contains(&module) {
                seen.push(module.clone());
                wanted.append(&mut import(&module, &mut program, read, files)?);
            }
        }
    }
    link(&mut program).map_err(|(line, message)| format!("{line}:1: {message}"))?;
    Ok(program)
}

// Adds one file's declarations and statements; gives back what it imports
fn append(program: &mut Program, mut part: Program) -> Vec<String> {
    program.functions.append(&mut part.functions);
    program.classes.append(&mut part.classes);
    program.interfaces.append(&mut part.interfaces);
    program.enums.append(&mut part.enums);
    program.consts.append(&mut part.consts);
    program.macros.append(&mut part.macros);
    program.extensions.append(&mut part.extensions);
    program.tests.append(&mut part.tests);
    program.statements.append(&mut part.statements);
    part.imports
}

// Loads "a.b" from a/b.nw, which may hold declarations only
fn import(
    module: &str,
    program: &mut Program,
    read: &dyn Fn(&str) -> Result<SourceFile, String>,
    files: &mut Vec<SourceFile>,
) -> Result<Vec<String>, String> {
    let name = format!("{}.nw", module.replace('.', "/"));
    let file = read(&name).map_err(|e| format!("cannot load module '{module}': {e}"))?;
    // Listed before it is read, so that a mistake in it can be shown
    let number = files.len();
    files.push(file);
    let part = parse(files[number].source.trim_start_matches('\u{feff}'), number)?;
    if let Some(statement) = part.statements.first() {
        return Err(format!("line {}: statements must be inside a function", statement.line));
    }
    Ok(append(program, part))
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
    for (number, (name, source)) in STANDARD.iter().enumerate() {
        // Core is always there, and so is what the built-in Decimal can do
        if number > 0 && !["Nawa.Decimal", "Nawa.Set", "Nawa.Memory", "Nawa.Result"].contains(name) && !imports.iter().any(|i| i == name) {
            continue;
        }
        let mut part = parse(source, LIBRARY + number).map_err(|e| (1, e))?;
        // A newer module never takes a name the program already uses
        if NEWER.contains(name) {
            // "Result.Ok" goes with "Result"
            part.classes.retain(|c| !own.iter().any(|o| c.name.split('.').next() == Some(o)));
            part.extensions.retain(|e| {
                !own.contains(&e.target.of.as_ref().map_or(&e.target, |t| t).name)
            });
        }
        program.classes.append(&mut part.classes);
        program.macros.append(&mut part.macros);
        program.extensions.append(&mut part.extensions);
    }
    crate::expand::expand(program)?;
    crate::types::rename(program, imports.iter().any(|i| i == "Nawa.Types"));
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
