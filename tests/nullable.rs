// Null kept as null, and escaped text kept as text, on the VM and built. Needs
// clang for the built program (NAWA_REQUIRE_CLANG makes its absence a failure).
use std::path::PathBuf;
use std::process::{Command, Output};

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace('\r', "")
}

#[test]
fn what_may_be_null_stays_so() {
    let clang = std::env::var("NAWA_CLANG").unwrap_or_else(|_| "clang".into());
    if Command::new(clang).arg("--version").output().is_err() {
        assert!(std::env::var_os("NAWA_REQUIRE_CLANG").is_none(), "clang is needed");
        return;
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let scratch = std::env::temp_dir().join(format!("nawa-nullable-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    let front = scratch.join(format!("nawa-front{}", std::env::consts::EXE_SUFFIX));
    let program = scratch.join(format!("p{}", std::env::consts::EXE_SUFFIX));
    let nawa = |words: &[&str]| -> Output {
        Command::new(env!("CARGO_BIN_EXE_nawa")).args(words).current_dir(&root)
            .env("NAWA_FRONT", &front).env("NAWA_LIBRARY", root.join("lib/Nawa"))
            .output().unwrap()
    };
    let built = nawa(&["--legacy-front", "build", "selfhost/module.nw", "-o", front.to_str().unwrap()]);
    assert!(built.status.success(), "{}", text(&built.stderr));

    let source = "tests/nullable/program.nw";
    let wanted = std::fs::read_to_string(root.join("tests/nullable/program.expected")).unwrap().replace('\r', "");
    let ran = nawa(&[source]);
    assert!(ran.status.success(), "{}", text(&ran.stderr));
    assert_eq!(text(&ran.stdout), wanted, "VM");
    let made = nawa(&["build", source, "-o", program.to_str().unwrap()]);
    assert!(made.status.success(), "{}", text(&made.stderr));
    let ran = Command::new(&program).output().unwrap();
    assert!(ran.status.success(), "{}", text(&ran.stderr));
    assert_eq!(text(&ran.stdout), wanted, "built");

    // A null is not equal to zero: built, this "assert" used to pass
    let failing = scratch.join("failing.nw");
    for (compared, said) in [("0 == p", "left is 0, right is null"), ("p == 0", "left is null, right is 0")] {
        std::fs::write(&failing, format!("function main() as Void\n    var p as Int? = null;\n    assert {compared};\nend\n")).unwrap();
        let ran = nawa(&[failing.to_str().unwrap()]);
        assert!(!ran.status.success() && text(&ran.stderr).contains(said), "VM, {compared}: {}", text(&ran.stderr));
        let made = nawa(&["build", failing.to_str().unwrap(), "-o", program.to_str().unwrap()]);
        assert!(made.status.success(), "{}", text(&made.stderr));
        let ran = Command::new(&program).output().unwrap();
        assert!(!ran.status.success() && text(&ran.stderr).contains(said), "built, {compared}: {}", text(&ran.stderr));
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
