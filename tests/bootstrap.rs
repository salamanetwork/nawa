// Bootstrapping through the NIR module: the front end written in Nawa, running
// on the VM, carries itself and the whole compiler in Nawa. Needs no clang.
// The VM of a debug build is far too slow for this, so it runs in release:
//
//   cargo test --release --test bootstrap
use std::path::Path;
use std::process::Command;

#[test]
#[cfg_attr(debug_assertions, ignore = "slow without optimisation: use --release")]
fn the_front_end_carries_itself_and_the_compiler() {
    let nawa = env!("CARGO_BIN_EXE_nawa");
    let selfhost = Path::new(env!("CARGO_MANIFEST_DIR")).join("selfhost");
    let scratch = std::env::temp_dir().join(format!("nawa-generations-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    let at = |name: &str| scratch.join(name).to_str().unwrap().to_string();
    let run = |args: &[&str]| {
        let out = Command::new(nawa).args(args).current_dir(&selfhost).output().unwrap();
        assert!(out.status.success(), "{args:?}: {}{}",
            String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    };
    let read = |name: &str| std::fs::read(scratch.join(name)).unwrap();
    let library = "../lib/Nawa";

    // The first module is written by the front end run from its source, each of
    // the next by the module before it
    run(&["module.nw", library, "module.nw", &at("first.nwm")]);
    run(&["run-module", &at("first.nwm"), library, "module.nw", &at("second.nwm")]);
    run(&["run-module", &at("second.nwm"), library, "module.nw", &at("third.nwm")]);
    assert!(read("first.nwm") == read("second.nwm"), "the second generation differs");
    assert!(read("second.nwm") == read("third.nwm"), "the third generation differs");

    // The compiler in Nawa carried by a module writes the same LLVM IR of
    // itself as when it is run from its source
    run(&["build.nw", library, "build.nw", &at("source.ll")]);
    run(&["module.nw", library, "build.nw", &at("build.nwm")]);
    run(&["run-module", &at("build.nwm"), library, "build.nw", &at("module.ll")]);
    assert!(read("source.ll") == read("module.ll"), "the compiler in a module writes other IR");
    let _ = std::fs::remove_dir_all(&scratch);
}
