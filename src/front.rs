//! EXPERIMENTAL: "nawa --new-front <file.nw>" runs a program through the front
//! end written in Nawa instead of the one here in Rust.
//!
//! The front end is a program of its own, "nawa-front", made once by
//! "nawa build selfhost/module.nw". It writes the program as a NIR module,
//! which is loaded, checked and run on the VM as "nawa run-module" does. So a
//! machine that runs it needs neither Rust nor LLVM.
//!
//! It is found next to "nawa", with the library in "lib/Nawa" beside them;
//! NAWA_FRONT and NAWA_LIBRARY name other places.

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

// A new folder that only this user can look into. It must not be there yet, so
// that nothing another user put at this name is used
pub fn private_folder() -> Result<PathBuf, String> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let folder = env::temp_dir().join(format!("nawa-front-{}-{nanos}", process::id()));
    let mut maker = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut maker, 0o700);
    maker.create(&folder).map_err(|e| format!("cannot make {}: {e}", folder.display()))?;
    Ok(folder)
}

/// The front end and the library, when both are there
pub fn installed() -> Result<(PathBuf, PathBuf), String> {
    let front = place("NAWA_FRONT", &format!("nawa-front{}", env::consts::EXE_SUFFIX))?;
    let library = place("NAWA_LIBRARY", "lib/Nawa")?;
    if !front.is_file() {
        return Err(format!(
            "the new front end is not at {} (make it with: nawa build selfhost/module.nw -o nawa-front)",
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
        None => return Err("the new front end stopped unexpectedly".into()),
    }
    let module = module.map_err(|e| format!("the new front end wrote no module: {e}"))?;
    // Lines of the program and of the library are quoted in reports, no others
    let own = Path::new(file).parent().filter(|p| !p.as_os_str().is_empty());
    Ok(Fronted { module, roots: vec![own.unwrap_or(Path::new(".")).to_path_buf(), library] })
}
