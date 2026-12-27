mod ast;
mod builtins;
mod bytecode;
mod checker;
mod classes;
mod compiler;
mod diagnostics;
mod expand;
mod heap;
mod lexer;
mod parser;
mod token;
mod vm;

use std::{env, fs, io, process};

fn run(source: &str, args: &[String]) -> Result<(), String> {
    let tokens = lexer::Lexer::new(source)
        .tokenize()
        .map_err(|e| format!("{}:{}: {}", e.line, e.column, e.message))?;
    let tree = parser::Parser::new(tokens)
        .parse_program()
        .map_err(|e| format!("{}:{}: {}", e.line, e.column, e.message))?;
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
    if let Err(message) = run(source, &args) {
        eprint!("{}", diagnostics::render(&path, source, &message));
        process::exit(1);
    }
}
