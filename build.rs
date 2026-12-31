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
    // A name for this runtime: it changes when anything the runtime is made of
    // changes (FNV-1a over the sources, and the version)
    let abi = abi_of(&env::var("CARGO_PKG_VERSION").unwrap());
    println!("cargo:rustc-env=NAWA_RT_ABI={abi}");
    let built = Command::new(env::var("RUSTC").unwrap())
        .env("NAWA_RT_ABI", &abi)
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

// The files build.rs watches, and every file of "runtime"
fn abi_of(version: &str) -> String {
    let mut files: Vec<PathBuf> = std::fs::read_dir("runtime")
        .expect("no runtime folder")
        .map(|entry| entry.unwrap().path())
        .filter(|path| !path.to_string_lossy().ends_with("_tests.rs"))
        .collect();
    for shared in ["owned", "diagnostics", "numbers", "sources", "text", "text_ops", "decimal", "meter", "system", "tasks"] {
        files.push(PathBuf::from(format!("src/{shared}.rs")));
    }
    files.sort();
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mut add = |bytes: &[u8]| {
        // Line endings differ between checkouts, not between runtimes
        for &byte in bytes.iter().filter(|&&b| b != b'\r') {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
        }
    };
    add(version.as_bytes());
    for file in files {
        add(std::fs::read(&file).expect("cannot read a source of the runtime").as_slice());
    }
    format!("{hash:016x}")
}
