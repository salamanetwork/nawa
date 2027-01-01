// main.rs: the "nawa" command. Picks what was asked (run, test, ir, build, repl,
// and the hidden commands used by the tests) and reports errors.

// Every source file of the compiler is one module
mod ast;
mod boxing;
mod builtins;
mod bytecode;
mod checker;
mod classes;
mod compiler;
mod decimal;
mod desugar;
mod dump;
mod serial;
mod diagnostics;
mod front;
mod front_repl;
mod expand;
mod generics;
mod heap;
mod lexer;
mod limits;
mod meter;
mod module;
mod natives;
mod system;
mod llvm;
mod nir;
mod text;
mod text_ops;
mod types;
mod loader;
mod namespaces;
mod numbers;
mod owned;
mod parser;
mod repl;
mod sources;
mod tasks;
mod templates;
mod token;
mod visit;
mod vm;

use loader::SourceFile;
use std::{env, fs, io, path::Path, process};

// Reads the program and the files it imports
fn load(path: &str, source: &str, files: &mut Vec<SourceFile>) -> Result<ast::Program, String> {
    // Modules are looked up next to the main file
    let folder = Path::new(path).parent().map(Path::to_path_buf).unwrap_or_default();
    let read = move |name: &str| {
        let full = folder.join(name);
        let shown = full.display().to_string();
        let source = fs::read_to_string(&full).map_err(|e| format!("{shown}: {e}"))?;
        Ok(SourceFile { path: shown, source })
    };
    loader::load(path, source, &read, files)
}

fn run(
    path: &str,
    source: &str,
    args: &[String],
    files: &mut Vec<SourceFile>,
) -> Result<(), String> {
    let tree = load(path, source, files)?;
    if !tree.functions.iter().any(|f| f.name == "main") {
        return Err("there is no 'main' function".into());
    }
    let code = compiler::compile(&tree)?;
    vm::run(&code, args, &mut io::stdin().lock(), &mut io::stdout())
}

// "nawa build file.nw [-o name] [--emit-llvm] [--no-source]": a program of its
// own. "nawa_front" says which front end writes the IR
fn build(
    path: &str,
    source: &str,
    options: &[String],
    files: &mut Vec<SourceFile>,
    nawa_front: bool,
) -> Result<(), String> {
    let mut output = None;
    let mut libraries = Vec::new();
    let mut only_ir = false;
    let mut with_source = true;
    let mut wanted = Library::default();
    let mut options = options.iter();
    while let Some(option) = options.next() {
        match option.as_str() {
            "--emit-object" => wanted.object = true,
            "--shared" => wanted.shared = true,
            "--emit-header" => wanted.header = Some(options.next().ok_or("'--emit-header' needs a file name")?.clone()),
            "--library-name" => wanted.name = Some(options.next().ok_or("'--library-name' needs a name")?.clone()),
            "-o" => output = Some(options.next().ok_or("'-o' needs a name")?.clone()),
            "--emit-llvm" => only_ir = true,
            "--no-source" => with_source = false,
            // The front end in Nawa reads this (selfhost/Llvm.nw)
            "--check-memory" => std::env::set_var("NAWA_CHECK_MEMORY", "1"),
            // Where the program's "external function"s are
            "--link" => libraries.push(options.next().ok_or("'--link' needs a library")?.clone()),
            other => return Err(format!("unknown option '{other}'")),
        }
    }
    if wanted.object || wanted.shared || wanted.header.is_some() {
        if only_ir {
            return Err("'--emit-llvm' is for a program: it cannot be used with the library options".into());
        }
        if !nawa_front {
            return Err("libraries are built by the front end written in Nawa, not the legacy one".into());
        }
        return build_library(path, output, libraries, with_source, wanted);
    }
    if wanted.name.is_some() {
        return Err("'--library-name' goes with '--emit-object', '--emit-header' or '--shared'".into());
    }
    let ir = if nawa_front {
        front::ir(path, with_source)?
    } else {
        legacy_ir(path, source, with_source, files)?
    };
    let stem = Path::new(path).file_stem().map_or_else(|| "program".into(), |s| s.to_string_lossy().into_owned());
    let ending = match () {
        _ if only_ir => ".ll",
        _ if cfg!(windows) => ".exe",
        _ => "",
    };
    let output = output.unwrap_or_else(|| format!("{stem}{ending}"));
    // Never write over the program being built
    if fs::canonicalize(&output).ok().map_or(false, |o| Some(o) == fs::canonicalize(path).ok()) {
        return Err(format!("'{output}' is the source file; choose another name with -o"));
    }
    if only_ir {
        fs::write(&output, ir).map_err(|e| format!("{output}: {e}"))
    } else {
        llvm::link::program_with(&ir, Path::new(&output), &libraries)
    }
}

// What "build" was asked for when it makes a library
#[derive(Default)]
struct Library {
    object: bool,
    shared: bool,
    header: Option<String>,
    name: Option<String>,
}

// "nawa build lib.nw --emit-object / --emit-header / --shared": nothing else is
// made, and no program
fn build_library(
    path: &str,
    output: Option<String>,
    libraries: Vec<String>,
    with_source: bool,
    wanted: Library,
) -> Result<(), String> {
    if wanted.object && wanted.shared {
        return Err("'--emit-object' and '--shared' make different things: ask for one".into());
    }
    if !wanted.shared && !libraries.is_empty() {
        return Err("'--link' goes with '--shared' here: an object or a header links nothing, the host does".into());
    }
    if !wanted.object && !wanted.shared && output.is_some() {
        return Err("'-o' names an object or a shared library; the header's name follows '--emit-header'".into());
    }
    let stem = Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let name = wanted.name.clone().unwrap_or(stem.clone());
    let letters = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !letters || !name.starts_with(|c: char| c.is_ascii_alphabetic()) || name.to_lowercase().starts_with("nawa") {
        return Err(format!(
            "'{name}' cannot name a library (ASCII letters, digits and '_', a letter first, not 'nawa'): \
             give one with --library-name"
        ));
    }
    let binary = output.or_else(|| {
        if wanted.object {
            Some(format!("{stem}{}", if cfg!(windows) { ".obj" } else { ".o" }))
        } else if wanted.shared {
            Some(if cfg!(windows) { format!("{name}.dll") } else { format!("lib{name}.so") })
        } else {
            None
        }
    });
    // Never write over the program, or one result over the other
    let same = |a: &str, b: &str| {
        a == b || fs::canonicalize(a).ok().is_some_and(|a| Some(a) == fs::canonicalize(b).ok())
    };
    for one in binary.iter().chain(wanted.header.iter()) {
        if same(one, path) {
            return Err(format!("'{one}' is the source file; choose another name"));
        }
    }
    if let (Some(a), Some(b)) = (&binary, &wanted.header) {
        if same(a, b) {
            return Err(format!("'{a}' is named for both the header and the library"));
        }
    }
    let (ir, header) = front::library(path, &name, llvm::link::ABI, with_source)?;
    if let Some(binary) = &binary {
        if wanted.shared {
            llvm::link::shared(&ir, Path::new(binary), &libraries)?;
        } else {
            llvm::link::object(&ir, Path::new(binary))?;
        }
    }
    if let Some(to) = &wanted.header {
        fs::write(to, header).map_err(|e| format!("{to}: {e}"))?;
    }
    Ok(())
}

// The IR as the legacy front end writes it
fn legacy_ir(
    path: &str,
    source: &str,
    with_source: bool,
    files: &mut Vec<SourceFile>,
) -> Result<String, String> {
    let tree = load(path, source, files)?;
    if !tree.functions.iter().any(|f| f.name == "main") {
        return Err("there is no 'main' function".into());
    }
    let (module, entry) = compiler::nir_program(&tree)?;
    // Error reports of the built program show the line they are about
    let embedded: Vec<SourceFile> = files.iter()
        .map(|f| SourceFile {
            path: f.path.clone(),
            source: if with_source { f.source.clone() } else { String::new() },
        })
        .collect();
    llvm::emit(&module, entry, &embedded)
}

// "nawa test file.nw": runs every "test" block. True if all of them pass.
fn test(path: &str, source: &str, files: &mut Vec<SourceFile>) -> Result<bool, String> {
    let code = compiler::compile(&load(path, source, files)?)?;
    Ok(run_tests(&code, path, files))
}

// Runs each test on its own and says how it went. True if all of them pass
fn run_tests(code: &bytecode::Bytecode, path: &str, files: &[SourceFile]) -> bool {
    let mut failed = 0;
    for (name, entry) in &code.tests {
        match vm::run_test(code, *entry, &mut io::stdin().lock(), &mut io::stdout()) {
            Ok(()) => println!("ok    {name}"),
            Err(message) => {
                failed += 1;
                println!("FAIL  {name}");
                print!("{}", diagnostics::render(path, files, &message));
            }
        }
    }
    println!("{} passed, {failed} failed", code.tests.len() - failed);
    failed == 0
}

// "nawa run-module program.nwm [arguments]": loads a NIR module, checks it and
// runs it on the VM. "run-module --test" runs its "test" blocks as "nawa test"
// does. With NAWA_TIMINGS set it says how long loading took
fn run_module(path: &str, args: &[String], testing: bool, roots: &[std::path::PathBuf]) {
    // A huge file is not even read into memory
    if fs::metadata(path).is_ok_and(|m| m.len() > 64 << 20) {
        eprintln!("{path}: the module is too large");
        process::exit(1);
    }
    run_module_text(path, &read_source(path), args, testing, roots);
}

// "run", "test" and "repl" through the front end in Nawa (front.rs)
fn nawa_front(args: &[String]) {
    if args.is_empty() || args == ["repl"] {
        let result = front_repl::Native::new().map(|mut front| {
            repl::run_with(&mut front, &mut io::stdin().lock(), &mut io::stdout())
        });
        match result {
            Ok(Ok(())) => return,
            Ok(Err(e)) => eprintln!("{e}"),
            Err(e) => eprintln!("{e}"),
        }
        process::exit(1);
    }
    let testing = args.first().map_or(false, |a| a == "test");
    let rest = &args[usize::from(testing)..];
    let Some(file) = rest.first() else {
        eprintln!("{USAGE}");
        process::exit(2);
    };
    // A file that cannot be read is told in the words the legacy front uses
    read_source(file);
    match front::compile(file, testing) {
        Ok(made) => run_module_text(file, &made.module, &rest[1..], testing, &made.roots),
        Err(message) => {
            eprintln!("{file}: {message}");
            process::exit(1);
        }
    }
}

// What the front end in Nawa does not take over: building goes through it too,
// but is handled with the legacy build's options (see "build")
const TOOLS: [&str; 11] = ["build", "link", "setup", "ir", "tokens", "run-module",
    "expressions", "statements", "tree", "linked", "declarations"];
const MORE_TOOLS: [&str; 6] = ["prepared", "checked", "--version", "-V", "--help", "-h"];

fn run_module_text(path: &str, text: &str, args: &[String], testing: bool,
                   roots: &[std::path::PathBuf]) {
    let start = std::time::Instant::now();
    let refuse = |e: String| -> ! {
        eprintln!("{path}: {e}");
        process::exit(1);
    };
    let unchecked = module::read(text).unwrap_or_else(|e| refuse(e));
    let read = start.elapsed();
    let checked = module::check(unchecked).unwrap_or_else(|e| refuse(e));
    let verified = start.elapsed();
    let code = module::bytecode(&checked).unwrap_or_else(|e| refuse(e));
    if env::var_os("NAWA_TIMINGS").is_some() {
        let all = start.elapsed();
        eprintln!("read {read:?}, check {:?}, bytecode {:?}", verified - read, all - verified);
    }
    let main = checked.files().first().map_or(path, String::as_str);
    if testing {
        let passed = run_tests(&code, main, &module::sources(&checked, roots));
        process::exit(if passed { 0 } else { 1 });
    }
    if let Err(message) = vm::run(&code, args, &mut io::stdin().lock(), &mut io::stdout()) {
        let files = module::sources(&checked, roots);
        eprint!("{}", diagnostics::render(main, &files, &message));
        process::exit(1);
    }
}

// "nawa tokens file.nw": what the lexer reads, "line:column token" a line
fn tokens(path: &str) {
    match lexer::Lexer::new(&read_source(path)).tokenize() {
        Ok(found) => {
            for token in found {
                println!("{}:{} {}", token.line, token.column, token.kind.describe());
            }
        }
        Err(e) => println!("error {}:{} {}", e.line, e.column, e.message),
    }
}

// "nawa expressions file": each line of the file is one expression, and its
// tree is written (dump.rs). For comparing with the parser written in Nawa
fn expressions(path: &str) {
    for line in read_source(path).lines().filter(|l| !l.trim().is_empty()) {
        let found = lexer::Lexer::new(line).tokenize()
            .map_err(|e| format!("error {} {}", e.column, e.message))
            .and_then(|tokens| {
                parser::Parser::new(tokens).parse_single_expression()
                    .map_err(|e| format!("error {} {}", e.column, e.message))
            });
        println!("{}", found.map_or_else(|e| e, |tree| dump::expr(&tree)));
    }
}

// "nawa statements file": the file holds pieces of code separated by lines of
// "---"; the tree of each piece is written on one line
fn statements(path: &str) {
    for piece in read_source(path).replace('\r', "").split("\n---\n") {
        let found = lexer::Lexer::new(piece).tokenize()
            .map_err(|e| format!("error {}:{} {}", e.line, e.column, e.message))
            .and_then(|tokens| {
                parser::Parser::new(tokens).parse_statements()
                    .map_err(|e| format!("error {}:{} {}", e.line, e.column, e.message))
            });
        println!("{}", found.map_or_else(|e| e, |body| dump::block(&body)));
    }
}

// "nawa tree file.nw": the declarations of one file, as the parser reads them,
// before imports and macros are looked at. A line "---" starts another file,
// so that many small cases fit in one
fn tree(path: &str) {
    for (number, piece) in read_source(path).replace('\r', "").split("\n---\n").enumerate() {
        if number > 0 {
            println!("---");
        }
        let found = lexer::Lexer::new(piece).tokenize()
            .map_err(|e| format!("error {}:{} {}", e.line, e.column, e.message))
            .and_then(|tokens| {
                parser::Parser::new(tokens).parse_file()
                    .map_err(|e| format!("error {}:{} {}", e.line, e.column, e.message))
            });
        println!("{}", found.map_or_else(|e| e, |program| dump::program(&program)));
    }
}

// "nawa linked file.nw": the tree of the whole program, the standard library
// included, as it is once the macros are expanded. For comparing with the
// loader written in Nawa
fn linked(path: &str) {
    match whole(path) {
        Ok(program) => println!("{}", dump::program(&program)),
        Err(message) => println!("error {message}"),
    }
}

// "nawa declarations file.nw": the names and class layouts the checker finds
fn declarations(path: &str) {
    match whole(path).and_then(|program| checker::declarations(&program)) {
        Ok(found) => println!("{found}"),
        Err(message) => println!("error {message}"),
    }
}

// "nawa prepared file.nw": the tree of the program once it is checked and the
// copies of functions are made. For comparing with Prepare.nw
fn prepared(path: &str) {
    let made = whole(path).and_then(|program| {
        templates::prepare(&program).map(|(ready, _, _)| dump::program(&ready))
    });
    match made {
        Ok(tree) => println!("{tree}"),
        Err(message) => println!("error {message}"),
    }
}

// "nawa checked file.nw": the first mistake the checker finds, or "ok"
fn checked(path: &str) {
    match whole(path) {
        Ok(program) => println!("{}", checker::report(&program)),
        Err(message) => println!("error {message}"),
    }
}

// The program in "path" with everything it imports, ready for the checker
fn whole(path: &str) -> Result<ast::Program, String> {
    let source = read_source(path);
    let folder = Path::new(path).parent().map(Path::to_path_buf).unwrap_or_default();
    let read = move |name: &str| {
        let full = folder.join(name);
        let shown = full.display().to_string();
        let source = fs::read_to_string(&full).map_err(|e| format!("{shown}: {e}"))?;
        Ok(loader::SourceFile { path: shown, source })
    };
    loader::linked(path, &source, &read, &mut Vec::new())
}

fn read_source(path: &str) -> String {
    let source = fs::read_to_string(path).unwrap_or_else(|e| {
        eprintln!("cannot read {path}: {e}");
        process::exit(1);
    });
    // Some Windows editors start the file with a BOM
    source.trim_start_matches('\u{feff}').to_string()
}

// All memory goes through the meter (meter.rs)
#[global_allocator]
static METER: meter::Meter = meter::Meter;

// The compiler walks the program as a tree, so it needs room for a deep one
const STACK: usize = 256 << 20;

// The work runs on a thread with a large stack: the compiler is recursive
// Takes "--module-path <folder>" out of the arguments. It is looked for up to
// the program's file; what follows the file belongs to the program, except for
// "build", whose options may be anywhere
fn take_module_paths(args: &mut Vec<String>) -> Result<Vec<String>, String> {
    let mut folders = Vec::new();
    // The same folder written twice is one folder
    let mut seen = Vec::new();
    let building = args.iter().find(|a| !a.starts_with("--")).is_some_and(|a| a == "build");
    let mut at = 0;
    while at < args.len() {
        if args[at] == "--module-path" {
            let Some(folder) = args.get(at + 1).cloned() else {
                return Err("'--module-path' needs a folder".into());
            };
            if !std::path::Path::new(&folder).is_dir() {
                return Err(format!("module path '{folder}' is not a folder"));
            }
            let real = std::fs::canonicalize(&folder).map_err(|e| format!("module path '{folder}': {e}"))?;
            if !seen.contains(&real) {
                seen.push(real);
                folders.push(folder);
            }
            args.drain(at..at + 2);
        } else if !building && args[at].ends_with(".nw") {
            break;
        } else {
            at += 1;
        }
    }
    Ok(folders)
}

fn main() {
    meter::start();
    match std::thread::Builder::new().stack_size(STACK).spawn(tool) {
        Ok(thread) => {
            if thread.join().is_err() {
                process::exit(101);
            }
        }
        Err(_) => tool(), // Not enough address space for it
    }
}

const USAGE: &str = "usage: nawa [repl]
       nawa <file.nw> [arguments]
       nawa test <file.nw>
       nawa ir <file.nw>
       nawa tokens <file.nw>
       nawa build <file.nw> [-o name] [--emit-llvm] [--no-source] [--check-memory] [--link <library>]
       nawa build <lib.nw> [--emit-object | --shared] [-o name] [--emit-header <file.h>]
                  [--library-name <name>] [--no-source] [--check-memory]   (a library for C)
       nawa link <file.ll> -o name    (IR from the compiler written in Nawa)
       nawa setup [folder]            (what nawac needs; without a folder, ~/.nawa)
       nawa --version
The front end is the one in Nawa: \"nawa-front\", next to nawa (or NAWA_FRONT).
\"--module-path <folder>\" before the file adds <folder>/Nawa/*.nw: experimental
modules, for this command only. It may be given more than once.
\"--warnings\" (or \"--warnings-as-errors\") before any of these shows warnings.
\"--legacy-front\" before any of these (or NAWA_LEGACY_FRONT=1) asks for the one in
Rust instead. It is never used unasked.";

// "nawa setup [folder]": the standard library's files, the runtime and the
// arguments for clang, so that nawac (selfhost/nawac.nw) works without "nawa"
fn setup(args: &[String]) {
    let home = env::var_os("HOME").or_else(|| env::var_os("USERPROFILE"));
    let folder = match (args, home) {
        ([folder], _) => std::path::PathBuf::from(folder),
        ([], Some(home)) => Path::new(&home).join(".nawa"),
        _ => {
            eprintln!("usage: nawa setup [folder]");
            process::exit(2);
        }
    };
    let made = loader::write_library(&folder.join("library"))
        .and_then(|()| llvm::link::write_runtime(&folder));
    match made {
        Ok(()) => println!("ready: {}", folder.display()),
        Err(message) => {
            eprintln!("{message}");
            process::exit(1);
        }
    }
}

// "nawa link file.ll -o name": IR that is already written, to clang with the
// runtime. The compiler written in Nawa (selfhost/build.nw, nawac.nw) ends here
fn link(args: &[String]) {
    let [source, flag, output] = args else {
        eprintln!("usage: nawa link <file.ll> -o name");
        process::exit(2);
    };
    let made = match (flag.as_str(), fs::read_to_string(source)) {
        ("-o", Ok(ir)) if source != output => llvm::link::program(&ir, Path::new(output)),
        ("-o", Ok(_)) => Err(format!("'{output}' is the IR file; choose another name with -o")),
        ("-o", Err(e)) => Err(format!("{source}: {e}")),
        _ => Err("usage: nawa link <file.ll> -o name".into()),
    };
    if let Err(message) = made {
        eprintln!("{message}");
        process::exit(1);
    }
}

fn tool() {
    let mut args: Vec<String> = env::args().skip(1).collect();
    // Warnings of the front end in Nawa (selfhost/Bindings.nw) are asked for;
    // they never stop a program unless "as errors"
    while let Some(one @ ("--warnings" | "--warnings-as-errors")) = args.first().map(String::as_str) {
        let how = if one == "--warnings" { "1" } else { "error" };
        env::set_var("NAWA_WARNINGS", how);
        args.remove(0);
    }
    let folders = match take_module_paths(&mut args) {
        Ok(folders) => folders,
        Err(message) => {
            eprintln!("{message}");
            process::exit(2);
        }
    };
    // Only the option activates them: a value from outside is not used
    if folders.is_empty() {
        env::remove_var(front::MODULE_PATH);
    } else {
        env::set_var(front::MODULE_PATH, folders.join("\n"));
    }
    // Which front end: "--legacy-front" or "--new-front" may say
    let asked = match args.first().map(String::as_str) {
        Some(one @ ("--legacy-front" | "--new-front")) => {
            let new = one == "--new-front";
            args.remove(0);
            Some(new)
        }
        _ => None,
    };
    // The front end in Nawa, always. The one in Rust only when it is asked for:
    // there is no quiet turning back to it when "nawa-front" is missing
    let legacy = env::var_os("NAWA_LEGACY_FRONT").is_some_and(|v| v == "1")
        && env::var_os("NAWA_FRONT").is_none();
    let in_nawa = asked.unwrap_or(!legacy);
    let first = args.first().map(String::as_str).unwrap_or("repl");
    if in_nawa && !TOOLS.contains(&first) && !MORE_TOOLS.contains(&first) {
        return nawa_front(&args);
    }
    let testing = args.first().map_or(false, |a| a == "test");
    let showing = args.first().map_or(false, |a| a == "ir");
    let building = args.first().map_or(false, |a| a == "build");
    if args.first().map_or(false, |a| a == "link") {
        return link(&args[1..]);
    }
    if args.first().map_or(false, |a| a == "setup") {
        return setup(&args[1..]);
    }
    // Experimental: runs a NIR module written by the compiler in Nawa
    // "run-module [--test] [--sources <folder>]... module.nwm [arguments]"
    if args.first().map_or(false, |a| a == "run-module") {
        let (mut testing, mut roots, mut at) = (false, Vec::new(), 1);
        loop {
            match args.get(at).map(String::as_str) {
                Some("--test") => testing = true,
                Some("--sources") if at + 1 < args.len() => {
                    at += 1;
                    roots.push(std::path::PathBuf::from(&args[at]));
                }
                _ => break,
            }
            at += 1;
        }
        if let Some(path) = args.get(at) {
            return run_module(path, &args[at + 1..], testing, &roots);
        }
    }
    if args.first().map_or(false, |a| a == "tokens") && args.len() == 2 {
        return tokens(&args[1]);
    }
    if args.first().map_or(false, |a| a == "expressions") && args.len() == 2 {
        return expressions(&args[1]);
    }
    if args.first().map_or(false, |a| a == "statements") && args.len() == 2 {
        return statements(&args[1]);
    }
    if args.first().map_or(false, |a| a == "tree") && args.len() == 2 {
        return tree(&args[1]);
    }
    if args.first().map_or(false, |a| a == "linked") && args.len() == 2 {
        return linked(&args[1]);
    }
    if args.first().map_or(false, |a| a == "declarations") && args.len() == 2 {
        return declarations(&args[1]);
    }
    if args.first().map_or(false, |a| a == "checked") && args.len() == 2 {
        return checked(&args[1]);
    }
    if args.first().map_or(false, |a| a == "prepared") && args.len() == 2 {
        return prepared(&args[1]);
    }
    // The front end in Rust does not look in module paths
    if !folders.is_empty() && !in_nawa {
        eprintln!("'--module-path' needs the front end written in Nawa");
        process::exit(2);
    }
    if testing || showing || building {
        args.remove(0);
    }
    if !testing && !showing && !building {
        match args.first().map(String::as_str) {
            Some("--version" | "-V") => {
                let front = if in_nawa { "Nawa" } else { "Rust, legacy" };
                return println!("nawa {} (front end: {front})", env!("CARGO_PKG_VERSION"));
            }
            Some("--help" | "-h") => return println!("{USAGE}"),
            _ => {}
        }
    }
    if !testing && !showing && !building && (args.is_empty() || args[0] == "repl") {
        let result = repl::run(&mut io::stdin().lock(), &mut io::stdout());
        if let Err(e) = result {
            eprintln!("{e}");
            process::exit(1);
        }
        return;
    }
    if args.is_empty() {
        eprintln!("{USAGE}");
        process::exit(2);
    }
    let path = args.remove(0);
    let source = read_source(&path);
    let mut files = Vec::new();
    let result = if showing {
        load(&path, &source, &mut files)
            .and_then(|tree| compiler::nir_text(&tree))
            .map(|text| {
                print!("{text}");
                true
            })
    } else if building {
        build(&path, &source, &args, &mut files, in_nawa).map(|()| true)
    } else if testing {
        test(&path, &source, &mut files)
    } else {
        run(&path, &source, &args, &mut files).map(|()| true)
    };
    match result {
        Ok(true) => {}
        Ok(false) => process::exit(1),
        Err(message) => {
            eprint!("{}", diagnostics::render(&path, &files, &message));
            process::exit(1);
        }
    }
}
