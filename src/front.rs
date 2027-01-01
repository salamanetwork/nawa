//! The front end of Nawa is the one written in Nawa (selfhost/). The one in Rust
//! here is the legacy one: Stage 0, which builds the first "nawa-front", and
//! what "--legacy-front" asks for.
//!
//! The front end is a program of its own, "nawa-front", made once by
//! "nawa --legacy-front build selfhost/module.nw". To run a program it writes a
//! NIR module, which is loaded, checked and run on the VM; to build one it
//! writes LLVM IR, which clang makes a program of. So a machine that only runs
//! programs needs neither Rust nor LLVM.
//!
//! It is found next to "nawa", with the library in "lib/Nawa" beside them;
//! NAWA_FRONT and NAWA_LIBRARY name other places. Where it is not there, "nawa"
//! uses the legacy front end.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{self, Command, Stdio};

/// The module of a program, and the folders its source lines may be read from
pub struct Fronted {
    pub module: String,
    pub roots: Vec<PathBuf>,
}

// The place named by the variable, or else "name" next to "nawa" itself
fn place(variable: &str, name: &str) -> Result<PathBuf, String> {
    if let Some(named) = env::var_os(variable) {
        return Ok(PathBuf::from(named));
    }
    let own = env::current_exe().map_err(|e| format!("cannot find where nawa is: {e}"))?;
    Ok(own.parent().unwrap_or(Path::new(".")).join(name))
}

// On Unix a new folder can be closed to other users while it is made. Windows
// has no such mode: a folder in the user's own temp folder is already private
#[cfg(unix)]
fn folder_maker() -> fs::DirBuilder {
    use std::os::unix::fs::DirBuilderExt;
    let mut maker = fs::DirBuilder::new();
    maker.mode(0o700);
    maker
}

#[cfg(not(unix))]
fn folder_maker() -> fs::DirBuilder {
    fs::DirBuilder::new()
}

// A new folder that only this user can look into. It must not be there yet, so
// that nothing another user put at this name is used
pub fn private_folder() -> Result<PathBuf, String> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let folder = env::temp_dir().join(format!("nawa-front-{}-{nanos}", process::id()));
    folder_maker().create(&folder).map_err(|e| format!("cannot make {}: {e}", folder.display()))?;
    Ok(folder)
}

/// The folders given with "--module-path". "nawa" itself puts them in the
/// environment, for the front end it starts
pub fn module_paths() -> Vec<PathBuf> {
    let listed = env::var(MODULE_PATH).unwrap_or_default();
    listed.split('\n').filter(|p| !p.is_empty()).map(PathBuf::from).collect()
}

pub const MODULE_PATH: &str = "NAWA_MODULE_PATH";

/// The front end and the library, when both are there
pub fn installed() -> Result<(PathBuf, PathBuf), String> {
    let front = place("NAWA_FRONT", &format!("nawa-front{}", env::consts::EXE_SUFFIX))?;
    let library = place("NAWA_LIBRARY", "lib/Nawa")?;
    if !front.is_file() {
        return Err(format!(
            "the front end is not at {}\nmake it with:  nawa --legacy-front build selfhost/module.nw -o nawa-front\nor ask for the old front end in Rust:  nawa --legacy-front ...",
            front.display()
        ));
    }
    if !library.is_dir() {
        return Err(format!("the library is not at {}", library.display()));
    }
    Ok((front, library))
}

/// Runs the front end on "file". A mistake in the program is reported by the
/// front end itself, and then this ends with its exit code
pub fn compile(file: &str, testing: bool) -> Result<Fronted, String> {
    let (front, library) = installed()?;
    let folder = private_folder()?;
    let out = folder.join("program.nwm");
    let mut command = Command::new(&front);
    command.arg(&library).arg(file).arg(&out);
    if testing {
        command.arg("test");
    }
    // What the program will read from its input is left for it
    let done = command.stdin(Stdio::null()).status();
    let module = fs::read_to_string(&out);
    let _ = fs::remove_dir_all(&folder);
    let done = done.map_err(|e| format!("cannot run {}: {e}", front.display()))?;
    match done.code() {
        Some(0) => {}
        Some(code) => process::exit(code),
        None => return Err("the front end stopped unexpectedly".into()),
    }
    let module = module.map_err(|e| format!("the front end wrote no module: {e}"))?;
    // Lines of the program and of the library are quoted in reports, no others
    let own = Path::new(file).parent().filter(|p| !p.as_os_str().is_empty());
    let mut roots = vec![own.unwrap_or(Path::new(".")).to_path_buf(), library];
    roots.extend(module_paths());
    Ok(Fronted { module, roots })
}

/// The LLVM IR of the program in "file". Mistakes are reported as in "compile"
pub fn ir(file: &str, with_source: bool) -> Result<String, String> {
    let (front, library) = installed()?;
    let folder = private_folder()?;
    let out = folder.join("program.ll");
    let mut command = Command::new(&front);
    command.arg("ir").arg(&library).arg(file).arg(&out);
    if !with_source {
        command.arg("no-source");
    }
    let done = command.stdin(Stdio::null()).status();
    let made = fs::read_to_string(&out);
    let _ = fs::remove_dir_all(&folder);
    let done = done.map_err(|e| format!("cannot run {}: {e}", front.display()))?;
    match done.code() {
        Some(0) => {}
        Some(code) => process::exit(code),
        None => return Err("the front end stopped unexpectedly".into()),
    }
    made.map_err(|e| format!("the front end wrote no IR: {e}"))
}

/// A library's LLVM IR and C header. Mistakes are reported as in "compile"
pub fn library(file: &str, name: &str, abi: &str, with_source: bool) -> Result<(String, String), String> {
    let (front, library) = installed()?;
    let folder = private_folder()?;
    let (ir, header) = (folder.join("library.ll"), folder.join("library.h"));
    let mut command = Command::new(&front);
    command.arg("lib").arg(&library).arg(file).arg(&ir).arg(&header).arg(name).arg(abi);
    if !with_source {
        command.arg("no-source");
    }
    let done = command.stdin(Stdio::null()).status();
    let made = fs::read_to_string(&ir).and_then(|ir| Ok((ir, fs::read_to_string(&header)?)));
    let _ = fs::remove_dir_all(&folder);
    let done = done.map_err(|e| format!("cannot run {}: {e}", front.display()))?;
    match done.code() {
        Some(0) => {}
        Some(code) => process::exit(code),
        None => return Err("the front end stopped unexpectedly".into()),
    }
    made.map_err(|e| format!("the front end wrote no library: {e}"))
}
