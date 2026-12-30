// Builds runtime/lib.rs into a static library that goes inside "nawa", so
// "nawa build" needs nothing but clang
use std::{env, path::PathBuf, process::Command};

fn main() {
    for used in ["runtime", "src/owned.rs", "src/diagnostics.rs", "src/numbers.rs", "src/sources.rs", "src/text.rs", "src/text_ops.rs", "src/decimal.rs", "src/meter.rs", "src/system.rs", "src/tasks.rs"] {
        println!("cargo:rerun-if-changed={used}");
    }
    // The runtime is compiled here and later embedded in the "nawa" binary with include_bytes!
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let windows = env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    let library = out.join(if windows { "nawart.lib" } else { "libnawart.a" });
    let built = Command::new(env::var("RUSTC").unwrap())
        .args(["--edition", "2021", "--crate-type", "staticlib", "--crate-name", "nawart"])
        .args(["-C", "opt-level=3", "-C", "panic=abort", "--print", "native-static-libs"])
        .args(["--target", &env::var("TARGET").unwrap()])
        .arg("-o")
        .arg(&library)
        .arg("runtime/lib.rs")
        .output()
        .expect("cannot run rustc for the runtime");
    let said = String::from_utf8_lossy(&built.stderr);
    assert!(built.status.success(), "the runtime did not build:\n{said}");
    // The system libraries the runtime needs when a program is linked
    let libraries = said.lines()
        .find_map(|line| line.split_once("native-static-libs:"))
        .map(|(_, list)| list.trim().to_string())
        .expect("rustc did not list the libraries to link");
    println!("cargo:rustc-env=NAWA_NATIVE_LIBS={libraries}");
    println!("cargo:rustc-env=NAWA_RUNTIME={}", library.display());
}
