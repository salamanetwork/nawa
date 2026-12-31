// Null kept as null, and escaped text kept as text. The VM of the front end in
// Rust needs no other tool; the front end in Nawa and built programs need clang
// (NAWA_REQUIRE_CLANG makes its absence a failure).
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const PROGRAMS: [&str; 3] = ["program", "matrix", "blocks"];

// What "assert" says about its two sides, in the order they were written
const FAILING: [(&str, &str, &str); 5] = [
    ("Int? = null", "0 == p", "left is 0, right is null"),
    ("Int? = null", "p == 0", "left is null, right is 0"),
    ("Int? = 3", "null == p", "left is null, right is 3"),
    ("Int? = 3", "p == null", "left is 3, right is null"),
    ("String? = \"x\"", "null == p", "left is null, right is x"),
];

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace('\r', "")
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn nawa(words: &[&str], front: Option<&Path>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_nawa"));
    match front {
        Some(front) => command.env("NAWA_FRONT", front).args(words),
        None => command.arg("--legacy-front").args(words),
    };
    command.current_dir(root()).env("NAWA_LIBRARY", root().join("lib/Nawa")).output().unwrap()
}

fn wanted(name: &str) -> String {
    std::fs::read_to_string(root().join(format!("tests/nullable/{name}.expected"))).unwrap().replace('\r', "")
}

// The same programs on the VM, and the same words when "assert" fails
fn check_vm(front: Option<&Path>, scratch: &Path) {
    for name in PROGRAMS {
        let ran = nawa(&[&format!("tests/nullable/{name}.nw")], front);
        assert!(ran.status.success(), "{name}: {}", text(&ran.stderr));
        assert_eq!(text(&ran.stdout), wanted(name), "VM, {name}");
    }
    // A text block reads the same when its lines end with "\r\n"
    let windows = scratch.join("crlf.nw");
    let source = std::fs::read_to_string(root().join("tests/nullable/blocks.nw")).unwrap();
    std::fs::write(&windows, source.replace('\r', "").replace('\n', "\r\n")).unwrap();
    let ran = nawa(&[windows.to_str().unwrap()], front);
    assert_eq!(text(&ran.stdout), wanted("blocks"), "CRLF: {}", text(&ran.stderr));
    for (number, (declared, compared, said)) in FAILING.iter().enumerate() {
        let file = failing(scratch, number, declared, compared);
        let ran = nawa(&[file.to_str().unwrap()], front);
        assert!(!ran.status.success() && text(&ran.stderr).contains(said), "VM, {compared}: {}", text(&ran.stderr));
    }
}

fn failing(scratch: &Path, number: usize, declared: &str, compared: &str) -> PathBuf {
    let file = scratch.join(format!("failing{number}.nw"));
    std::fs::write(&file, format!("function main() as Void\n    var p as {declared};\n    assert {compared};\nend\n")).unwrap();
    file
}

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("nawa-nullable-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn what_may_be_null_stays_so_on_the_vm() {
    let scratch = scratch("vm");
    check_vm(None, &scratch);
    let _ = std::fs::remove_dir_all(&scratch);
}

#[test]
fn what_may_be_null_stays_so_built_and_in_the_new_front() {
    let clang = std::env::var("NAWA_CLANG").unwrap_or_else(|_| "clang".into());
    if Command::new(clang).arg("--version").output().is_err() {
        assert!(std::env::var_os("NAWA_REQUIRE_CLANG").is_none(), "clang is needed");
        return;
    }
    let scratch = scratch("built");
    let front = scratch.join(format!("nawa-front{}", std::env::consts::EXE_SUFFIX));
    let program = scratch.join(format!("p{}", std::env::consts::EXE_SUFFIX));
    let built = nawa(&["build", "selfhost/module.nw", "-o", front.to_str().unwrap()], None);
    assert!(built.status.success(), "{}", text(&built.stderr));
    check_vm(Some(&front), &scratch);

    for front in [None, Some(front.as_path())] {
        let which = if front.is_some() { "new" } else { "legacy" };
        for name in PROGRAMS {
            let source = format!("tests/nullable/{name}.nw");
            let made = nawa(&["build", &source, "-o", program.to_str().unwrap()], front);
            assert!(made.status.success(), "{which}, {name}: {}", text(&made.stderr));
            let ran = Command::new(&program).output().unwrap();
            assert!(ran.status.success(), "{which}, {name}: {}", text(&ran.stderr));
            assert_eq!(text(&ran.stdout), wanted(name), "built, {which}, {name}");
        }
        for (number, (declared, compared, said)) in FAILING.iter().enumerate() {
            let file = failing(&scratch, number, declared, compared);
            let made = nawa(&["build", file.to_str().unwrap(), "-o", program.to_str().unwrap()], front);
            assert!(made.status.success(), "{}", text(&made.stderr));
            let ran = Command::new(&program).output().unwrap();
            assert!(!ran.status.success() && text(&ran.stderr).contains(said), "built, {which}, {compared}: {}", text(&ran.stderr));
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
