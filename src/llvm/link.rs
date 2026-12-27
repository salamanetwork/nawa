// Hands the IR and the runtime to clang
use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::path::{Path, PathBuf};
use std::process::Command;

const RUNTIME: &[u8] = include_bytes!(env!("NAWA_RUNTIME"));
const NATIVE_LIBS: &str = env!("NAWA_NATIVE_LIBS");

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

// Writes the IR and the runtime into a private folder and runs clang on them
pub fn program(ir: &str, output: &Path) -> Result<(), String> {
    let folder = own_folder()?;
    let windows = cfg!(target_env = "msvc");
    let library = folder.join(if windows { "nawart.lib" } else { "libnawart.a" });
    let source = folder.join("program.ll");
    let fail = |e: std::io::Error| format!("cannot write in {}: {e}", folder.display());
    std::fs::write(&source, ir).map_err(fail)?;
    std::fs::write(&library, RUNTIME).map_err(fail)?;

    let name = clang();
    let mut command = Command::new(&name);
    command.args(["-O2", "-Wno-override-module"]).arg(&source).arg(&library).arg("-o").arg(output);
    if windows {
        // The runtime is built against the DLL form of the C library
        command.arg("-fms-runtime-lib=dll");
        // Room for 10000 calls; Windows gives a program 1 MB by default
        command.args(["-Xlinker", "/STACK:16777216"]);
    }
    command.args(library_arguments(NATIVE_LIBS));
    let ran = command.output();
    let _ = std::fs::remove_dir_all(&folder);
    let ran = ran.map_err(|e| {
        format!("cannot run '{name}': {e}. Install LLVM 23.1, or set NAWA_CLANG to clang's path")
    })?;
    if !ran.status.success() {
        return Err(format!("clang failed:\n{}", String::from_utf8_lossy(&ran.stderr).trim_end()));
    }
    Ok(())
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
