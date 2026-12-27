mod ast;
mod builtins;
mod bytecode;
mod checker;
mod classes;
mod compiler;
mod diagnostics;
mod expand;
mod generics;
mod heap;
mod lexer;
mod loader;
mod parser;
mod token;
mod visit;
mod vm;

use loader::SourceFile;
use std::{env, fs, io, path::Path, process};

fn run(
    path: &str,
    source: &str,
    args: &[String],
    files: &mut Vec<SourceFile>,
) -> Result<(), String> {
    // Modules are looked up next to the main file
    let folder = Path::new(path).parent().map(Path::to_path_buf).unwrap_or_default();
    let read = move |name: &str| {
        let full = folder.join(name);
        let shown = full.display().to_string();
        let source = fs::read_to_string(&full).map_err(|e| format!("{shown}: {e}"))?;
        Ok(SourceFile { path: shown, source })
    };
    let tree = loader::load(path, source, &read, files)?;
    if let Some(statement) = tree.statements.first() {
        return Err(format!("line {}: statements must be inside a function", statement.line));
    }
    if !tree.functions.iter().any(|f| f.name == "main") {
        return Err("there is no 'main' function".into());
    }
    let code = compiler::compile(&tree)?;
    vm::run(&code, args, &mut io::stdin().lock(), &mut io::stdout())
}

fn main() {
    let Some(path) = env::args().nth(1) else {
        eprintln!("usage: nawa <file.nw> [arguments]");
        process::exit(2);
    };
    let source = fs::read_to_string(&path).unwrap_or_else(|e| {
        eprintln!("cannot read {path}: {e}");
        process::exit(1);
    });
    // Some Windows editors start the file with a BOM
    let source = source.trim_start_matches('\u{feff}');
    let args: Vec<String> = env::args().skip(2).collect();
    let mut files = Vec::new();
    if let Err(message) = run(&path, source, &args, &mut files) {
        eprint!("{}", diagnostics::render(&path, &files, &message));
        process::exit(1);
    }
}
