// loader.rs: turns the main file and everything it imports into one Program.
//
// The steps, in order (this is the whole "front end" before type checking):
//   1. read a file, lex it, parse it          (parse)
//   2. follow its imports, each file once     (combine)
//   3. apply "as" names between the files     (namespaces.rs)
//   4. add the parts of the standard library  (link)
//   5. expand macros, apply type aliases, copy generics, remove shorthand forms
// The result is one Program that the checker sees as if it were one big file.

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

// include_str! puts the text of each library file inside the nawa program when
// it is compiled, so installing Nawa is copying one file. The position in this
// list is the module's number: its lines are counted from
// (LIBRARY + number) * STRIDE, which is how an error knows its file
// The standard library is inside the program, so there is one file to copy
const STANDARD: [(&str, &str); 21] = [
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
    ("Nawa.FFI", include_str!("../lib/Nawa/FFI.nw")),
    ("Nawa.ReadOnly", include_str!("../lib/Nawa/ReadOnly.nw")),
];

/// Writes the files of the standard library into "folder", for a compiler that
/// reads them from disk (selfhost/nawac.nw)
pub fn write_library(folder: &std::path::Path) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("cannot write in {}: {e}", folder.display());
    std::fs::create_dir_all(folder).map_err(fail)?;
    for (module, text) in STANDARD {
        let name = module.trim_start_matches("Nawa.");
        std::fs::write(folder.join(format!("{name}.nw")), text).map_err(fail)?;
    }
    Ok(())
}

const FOR_BUILT_ONLY: &str = "Nawa.FFI";

/// The module a line of the standard library is in
pub fn library_name(line: usize) -> Option<&'static str> {
    (line / STRIDE).checked_sub(LIBRARY).and_then(|n| crate::sources::MODULES.get(n)).copied()
}

// A program written before a module existed may already use its names (a class
// "Set", a function "now"). Those programs must keep working, so these modules
// step aside instead of reporting "defined twice"
// Modules added after 0.3: a program's own type of the same name wins
const NEWER: [&str; 15] = [
    "Nawa.Process", "Nawa.Text", "Nawa.Decimal", "Nawa.Set", "Nawa.Memory", "Nawa.Result", "Nawa.Path",
    "Nawa.Directory", "Nawa.Env", "Nawa.Time", "Nawa.Random", "Nawa.Json", "Nawa.Event", "Nawa.Tasks", "Nawa.ReadOnly",
];

// "read" is a parameter, not File::open, so that tests and the REPL can give
// files that are not on disk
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

// A small program needs no "function main": its loose statements are wrapped
// in "function main(args as Array of String) as Void throws". Later passes then
// know only one kind of program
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

// A work list: "parts" grows while it is walked. Reading a file may show more
// imports; "modules" remembers what was read, so two files that import each other
// do not loop. Names are resolved only after ALL files are read, because "as"
// must know what the other file declares
// Reads every file that "parts" import, then puts them all into "program"
fn combine(
    program: &mut Program,
    mut parts: Vec<(Option<String>, Program)>,
    read: &dyn Fn(&str) -> Result<SourceFile, String>,
    files: &mut Vec<SourceFile>,
) -> Result<(), String> {
    let mut imports: Vec<Imports> = Vec::new();
    let mut modules: HashMap<String, Module> = HashMap::new();
    // "parts[0]" is the main file; "next" is the file whose imports are read now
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
            // One plain import is enough to make the module's names shared by everyone.
            // Only a module that every importer names with "as" keeps its names apart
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

// The REPL parses each input as its own "file" (its own line numbers), then
// joins them all again from the start for every new input
/// The inputs of a REPL session, in order. Files that an input imports are
/// numbered right after it, so earlier lines keep their numbers.
pub fn load_session(
    inputs: &[String],
    read: &dyn Fn(&str) -> Result<SourceFile, String>,
    files: &mut Vec<SourceFile>,
) -> Result<Program, String> {
    let mut program = Program::default();
    // A session may use the whole standard library without asking
    // Not Nawa.FFI: it is for built programs, and the REPL runs on the VM
    program.imports = STANDARD.iter().map(|(name, _)| name.to_string()).filter(|n| n != FOR_BUILT_ONLY).collect();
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

// "shop.Order" is shop/Order.nw beside the main file. An imported file declares
// things only; loose statements would have no clear moment to run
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
    if number >= LIBRARY {
        return Err(format!("1:1: a program may have at most {LIBRARY} source files"));
    }
    files.push(file);
    // Windows editors may start a file with a BOM (bytes that mark UTF-8); it is
    // not part of the code
    let part = parse(files[number].source.trim_start_matches('\u{feff}'), number)?;
    if let Some(statement) = part.statements.first() {
        return Err(format!("line {}: statements must be inside a function", statement.line));
    }
    Ok(part)
}

// Returns (line, message), because at this point every mistake belongs to a
// line that already carries its file number
/// Adds the standard library the program asks for, then expands the macros
/// and runs the passes that simplify the tree
pub fn link(program: &mut Program) -> Result<(), (usize, String)> {
    let types = add_library(program)?;
    // The order matters: macros first, because their bodies may use type aliases
    // and generics; desugar last, because the others may create the forms it removes
    crate::expand::expand(program)?;
    crate::types::rename(program, types)?;
    crate::generics::expand(program)?;
    crate::desugar::desugar(program)
}

/// The program as far as the loader written in Nawa (selfhost/Loader.nw) takes
/// it, for "nawa linked": everything that happens before the checker
pub fn linked(
    path: &str,
    source: &str,
    read: &dyn Fn(&str) -> Result<SourceFile, String>,
    files: &mut Vec<SourceFile>,
) -> Result<Program, String> {
    files.push(SourceFile { path: path.into(), source: source.into() });
    let mut program = Program::default();
    let mut own = parse(source, 0)?;
    script(&mut own)?;
    combine(&mut program, vec![(None, own)], read, files)?;
    add_library(&mut program)
        .and_then(|types| {
            crate::expand::expand(&mut program)?;
            crate::types::rename(&mut program, types)?;
            crate::generics::expand(&mut program)?;
            crate::desugar::desugar(&mut program)
        })
        .map_err(|(line, message)| format!("{line}:1: {message}"))?;
    Ok(program)
}

// Adds the standard modules. True if "Nawa.Types" was asked for
fn add_library(program: &mut Program) -> Result<bool, (usize, String)> {
    let imports = std::mem::take(&mut program.imports);
    if let Some(other) = imports.iter().find(|i| !STANDARD.iter().any(|(n, _)| n == i)) {
        return Err((1, format!("unknown module '{other}'")));
    }
    // This front end does not read it: it has no native memory
    if imports.iter().any(|i| i == FOR_BUILT_ONLY) {
        return Err((1, format!("'{FOR_BUILT_ONLY}' is for built programs: use 'nawa build'")));
    }
    // Names the program declares itself; a newer module must not take one of them
    let own: Vec<String> = program.classes.iter().map(|c| c.name.clone())
        .chain(program.interfaces.iter().map(|i| i.name.clone()))
        .chain(program.enums.iter().map(|e| e.name.clone()))
        .chain(program.consts.iter().map(|c| c.name.clone()))
        .chain(program.aliases.iter().map(|a| a.0.clone()))
        .collect();
    let functions: Vec<String> = program.functions.iter().map(|f| f.name.clone()).collect();
    for (number, (name, source)) in STANDARD.iter().enumerate() {
        // Core (number 0) is always added. The listed modules are added even without
        // "import" because built-in types or syntax need them (Decimal, "spawn"...);
        // for the newer ones the retain calls below remove what the program redefines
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
        // Constants and other names of types belong to a module like the rest
        if NEWER.contains(name) {
            part.enums.retain(|e| !own.contains(&e.name));
            part.consts.retain(|c| !own.contains(&c.name));
            part.aliases.retain(|a| !own.contains(&a.0));
        }
        program.enums.append(&mut part.enums);
        program.consts.append(&mut part.consts);
        program.aliases.append(&mut part.aliases);
    }
    Ok(imports.iter().any(|i| i == "Nawa.Types"))
}

fn parse(source: &str, file: usize) -> Result<Program, String> {
    let tokens = Lexer::new(source)
        // Line 5 of file 2 is the number 2,000,005. One number carries file and line
        // through every later stage, with no extra field anywhere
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
