// Hands the IR and the runtime to clang
use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::path::{Path, PathBuf};
use std::process::Command;

const RUNTIME: &[u8] = include_bytes!(env!("NAWA_RUNTIME"));
const NATIVE_LIBS: &str = env!("NAWA_NATIVE_LIBS");
/// The name of this runtime: a library made for it links with no other
pub const ABI: &str = env!("NAWA_RT_ABI");

/// The clang to use: NAWA_CLANG, or the one on the PATH
pub fn clang() -> String {
    std::env::var("NAWA_CLANG").unwrap_or_else(|_| "clang".into())
}

// rustc names the libraries as the linker takes them; clang wants its own way
fn library_arguments(list: &str) -> Vec<String> {
    let mut found = Vec::new();
    for item in list.split_whitespace() {
        if item.starts_with('/') {
            found.extend(["-Xlinker".into(), item.into()]);
        } else if let Some(name) = item.strip_suffix(".lib") {
            found.push(format!("-l{name}"));
        } else {
            found.push(item.into());
        }
    }
    found
}

// A new folder that only this user can use. Its name cannot be guessed, and one
// that is already there is never taken: others can write in the shared folder.
fn own_folder() -> Result<PathBuf, String> {
    let random = RandomState::new();
    let mut last = None;
    for attempt in 0..100_u32 {
        let name = format!("nawa-build-{:016x}", random.hash_one((std::process::id(), attempt)));
        let folder = std::env::temp_dir().join(name);
        #[allow(unused_mut)]
        let mut builder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        match builder.create(&folder) {
            Ok(()) => return Ok(folder),
            Err(e) => last = Some(format!("cannot make {}: {e}", folder.display())),
        }
    }
    Err(last.unwrap_or_else(|| "cannot make a temporary folder".into()))
}

fn runtime_name() -> &'static str {
    if cfg!(target_env = "msvc") { "nawart.lib" } else { "libnawart.a" }
}

// What clang is told after "program.ll <runtime> -o <name>"
fn closing_arguments() -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    if cfg!(target_env = "msvc") {
        // The runtime is built against the DLL form of the C library
        found.push("-fms-runtime-lib=dll".into());
        // Room for 10000 calls; Windows gives a program 1 MB by default. It is
        // only address space until it is used
        found.extend(["-Xlinker".into(), "/STACK:67108864".into()]);
    }
    found.extend(library_arguments(NATIVE_LIBS));
    found
}

// What a C host of a library links with: no option about a program's own stack
fn host_arguments() -> Vec<String> {
    let mut found = closing_arguments();
    if let Some(at) = found.iter().position(|a| a.starts_with("/STACK:")) {
        found.drain(at - 1..=at);
    }
    found
}

/// Writes what a compiler outside this program needs to call clang itself
/// (selfhost/nawac.nw): the runtime, and one closing argument on each line.
/// "host.args" is for a C host of a library: the system libraries only, without
/// what concerns a NAWA program itself (its stack size on Windows)
pub fn write_runtime(folder: &Path) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("cannot write in {}: {e}", folder.display());
    std::fs::create_dir_all(folder).map_err(fail)?;
    std::fs::write(folder.join(runtime_name()), RUNTIME).map_err(fail)?;
    std::fs::write(folder.join("runtime.abi"), ABI).map_err(fail)?;
    std::fs::write(folder.join("clang.args"), closing_arguments().join("\n")).map_err(fail)?;
    std::fs::write(folder.join("host.args"), host_arguments().join("\n")).map_err(fail)
}

// Writes the IR and the runtime into a private folder and runs clang on them
pub fn program(ir: &str, output: &Path) -> Result<(), String> {
    program_with(ir, output, &[])
}

/// "libraries": what "--link" said, a name ("m") or a file ("ffi.o", "x.lib")
pub fn program_with(ir: &str, output: &Path, libraries: &[String]) -> Result<(), String> {
    with_folder(|folder| linked(folder, ir, output, libraries, &[], closing_arguments()))
}

/// The object file of a library's IR: ELF on Linux, COFF on Windows. The
/// runtime is not in it
pub fn object(ir: &str, output: &Path) -> Result<(), String> {
    with_folder(|folder| {
        let source = written(folder, "library.ll", ir)?;
        let mut command = Command::new(clang());
        command.args(["-c", "-O2", "-Wno-override-module"]);
        // It may become part of a shared library or of any program
        if !cfg!(windows) {
            command.arg("-fPIC");
        }
        command.arg(&source).arg("-o").arg(output);
        run(command)
    })
}

/// The symbols a library shows: the comments at the top of its IR
fn exports(ir: &str) -> Vec<&str> {
    ir.lines().map_while(|line| line.strip_prefix("; nawa-export: ")).collect()
}

/// A shared library (".so", or ".dll" with its import ".lib") that shows the
/// exports, init and shutdown, and nothing of the program or the runtime
pub fn shared(ir: &str, output: &Path, libraries: &[String]) -> Result<(), String> {
    let symbols = exports(ir);
    with_folder(|folder| {
        let mut first: Vec<String> = vec!["-shared".into()];
        // The stack of a library's calls is the host thread's
        let closing = host_arguments();
        if cfg!(windows) {
            let list = written(folder, "exports.def", &format!("EXPORTS\n{}\n", symbols.join("\n")))?;
            for option in [format!("/DEF:{}", list.display()),
                           format!("/IMPLIB:{}", output.with_extension("lib").display())] {
                first.extend(["-Xlinker".into(), option]);
            }
        } else {
            let shown: String = symbols.iter().map(|s| format!("    {s};\n")).collect();
            let list = written(folder, "exports.map", &format!("{{\n  global:\n{shown}  local: *;\n}};\n"))?;
            first.extend([
                "-fPIC".into(),
                format!("-Wl,--version-script={}", list.display()),
                "-Wl,--exclude-libs,ALL".into(),
                // It stays loaded: thread-local state and task stacks point into it
                "-Wl,-z,nodelete".into(),
                // Nothing may be left to be found when it is loaded
                "-Wl,-z,defs".into(),
            ]);
        }
        linked(folder, ir, output, libraries, &first, closing)
    })
}

fn with_folder(work: impl FnOnce(&Path) -> Result<(), String>) -> Result<(), String> {
    let folder = own_folder()?;
    let done = work(&folder);
    let _ = std::fs::remove_dir_all(&folder);
    done
}

fn written(folder: &Path, name: &str, text: &str) -> Result<PathBuf, String> {
    let path = folder.join(name);
    std::fs::write(&path, text).map_err(|e| format!("cannot write in {}: {e}", folder.display()))?;
    Ok(path)
}

fn run(mut command: Command) -> Result<(), String> {
    let name = command.get_program().to_string_lossy().into_owned();
    let ran = command.output().map_err(|e| {
        format!("cannot run '{name}': {e}. Install LLVM 23.1, or set NAWA_CLANG to clang's path")
    })?;
    if !ran.status.success() {
        return Err(format!("clang failed:\n{}", String::from_utf8_lossy(&ran.stderr).trim_end()));
    }
    Ok(())
}

fn linked(folder: &Path, ir: &str, output: &Path, libraries: &[String], first: &[String],
          closing: Vec<String>) -> Result<(), String> {
    let library = folder.join(runtime_name());
    let source = written(folder, "program.ll", ir)?;
    std::fs::write(&library, RUNTIME).map_err(|e| format!("cannot write in {}: {e}", folder.display()))?;

    let mut command = Command::new(clang());
    command.args(["-O2", "-Wno-override-module"]).args(first).arg(&source).arg(&library)
        .arg("-o").arg(output);
    for one in libraries {
        if one.contains(['/', '\\', '.']) {
            command.arg(one);
        } else {
            command.arg(format!("-l{one}"));
        }
    }
    command.args(closing);
    run(command)
}

#[cfg(test)]
mod tests {
    #[test]
    fn libraries_in_both_styles() {
        assert_eq!(
            super::library_arguments("kernel32.lib ws2_32.lib /defaultlib:msvcrt -lm"),
            ["-lkernel32", "-lws2_32", "-Xlinker", "/defaultlib:msvcrt", "-lm"],
        );
    }
}
