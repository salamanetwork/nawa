// The runtime of built programs is a library of its own, so "cargo test" does
// not reach its tests: they are built here and run
use std::path::Path;
use std::process::Command;

#[test]
fn the_tests_of_the_runtime_pass() {
    let program = std::env::temp_dir()
        .join(format!("nawa-runtime-tests-{}{}", std::process::id(), std::env::consts::EXE_SUFFIX));
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".into());
    let made = Command::new(rustc)
        .args(["--edition", "2021", "--test", "--crate-name", "nawart_tests", "runtime/lib.rs", "-o"])
        .arg(&program)
        .env("NAWA_RT_ABI", "test")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")))
        .output()
        .expect("cannot run rustc");
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
    let ran = Command::new(&program).output().unwrap();
    let _ = std::fs::remove_file(&program);
    let said = String::from_utf8_lossy(&ran.stdout);
    assert!(ran.status.success() && said.contains("foreign_ranges_and_what_nawa_knows ... ok")
        && said.contains("the_states_of_a_library ... ok"), "{said}");
}
