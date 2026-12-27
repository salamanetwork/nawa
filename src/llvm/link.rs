// Hands the IR and the runtime to clang
use std::path::Path;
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

pub fn program(ir: &str, output: &Path) -> Result<(), String> {
    // A folder of its own, so two builds at once do not meet
    static NUMBER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let number = NUMBER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let folder = std::env::temp_dir().join(format!("nawa-build-{}-{number}", std::process::id()));
    let windows = cfg!(target_env = "msvc");
    let library = folder.join(if windows { "nawart.lib" } else { "libnawart.a" });
    let source = folder.join("program.ll");
    let fail = |e: std::io::Error| format!("cannot write in {}: {e}", folder.display());
    std::fs::create_dir_all(&folder).map_err(fail)?;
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
