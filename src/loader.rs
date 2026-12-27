// A program may be split over several files. "import shop.Order;" loads
// shop/Order.nw from the folder of the main file. Every file is loaded once,
// and all declarations share one set of names.
use crate::ast::Program;
use crate::lexer::Lexer;
use crate::parser::Parser;

/// A line number holds the file too: file * STRIDE + line in that file
pub const STRIDE: usize = 1_000_000;

pub struct SourceFile {
    pub path: String,
    pub source: String,
}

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
        // The standard modules stay in the list for the later steps
        if module.starts_with("Nawa.") {
            program.imports.push(module);
            continue;
        }
        let name = format!("{}.nw", module.replace('.', "/"));
        let file = read(&name).map_err(|e| format!("cannot load module '{module}': {e}"))?;
        let number = files.len();
        let mut part = parse(file.source.trim_start_matches('\u{feff}'), number)?;
        files.push(file);
        if let Some(statement) = part.statements.first() {
            return Err(format!("line {}: statements must be inside a function", statement.line));
        }
        wanted.append(&mut part.imports);
        program.functions.append(&mut part.functions);
        program.classes.append(&mut part.classes);
        program.interfaces.append(&mut part.interfaces);
        program.enums.append(&mut part.enums);
        program.consts.append(&mut part.consts);
        program.macros.append(&mut part.macros);
    }
    crate::expand::expand(&mut program)
        .map_err(|(line, message)| format!("{line}:1: {message}"))?;
    Ok(program)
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
