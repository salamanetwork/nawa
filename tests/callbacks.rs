// Function values and generic functions that take them. The legacy front end
// needs no other tool; the front end written in Nawa and built programs need
// clang (NAWA_REQUIRE_CLANG makes its absence a failure).
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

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

const PROGRAMS: [&str; 5] = ["names", "captures", "values", "generic", "workload"];

fn wanted(name: &str) -> String {
    std::fs::read_to_string(root().join(format!("tests/callbacks/{name}.expected"))).unwrap().replace('\r', "")
}

// The programs give the same words, and what is not allowed is refused
fn check(front: Option<&Path>, folder: &Path) {
    for name in PROGRAMS {
        let ran = nawa(&[&format!("tests/callbacks/{name}.nw")], front);
        assert!(ran.status.success(), "{name}: {}", text(&ran.stderr));
        assert_eq!(text(&ran.stdout), wanted(name), "{name}: {}", text(&ran.stderr));
        assert_eq!(text(&ran.stderr), "", "{name}");
    }
    let refused = std::fs::read_to_string(root().join("tests/callbacks/refused.txt")).unwrap().replace('\r', "");
    for case in refused.lines() {
        let parts: Vec<&str> = case.split('\t').collect();
        let (top, body, said) = (parts[0], parts[1], parts[2]);
        let file = folder.join("refused.nw");
        std::fs::write(&file, format!("import Nawa.IO;\n{top}\nfunction main() as Void\n    {body}\nend\n")).unwrap();
        let ran = nawa(&[file.to_str().unwrap()], front);
        // "a|b": the two front ends refuse it for different reasons
        let err = text(&ran.stderr);
        // A fourth field "allowed": the front end written in Nawa takes it
        if front.is_some() && parts.get(3) == Some(&"allowed") {
            assert!(ran.status.success(), "{body}: {err}");
        } else {
            assert!(!ran.status.success() && said.split('|').any(|one| err.contains(one)), "{body}: {err}");
        }
    }
}

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("nawa-callbacks-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn callbacks_work_on_the_vm() {
    let folder = scratch("vm");
    check(None, &folder);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn callbacks_are_the_same_built_and_in_the_new_front() {
    let clang = std::env::var("NAWA_CLANG").unwrap_or_else(|_| "clang".into());
    if Command::new(clang).arg("--version").output().is_err() {
        assert!(std::env::var_os("NAWA_REQUIRE_CLANG").is_none(), "clang is required but is not there");
        eprintln!("skipped: no clang");
        return;
    }
    let folder = scratch("built");
    let front = folder.join(if cfg!(windows) { "front.exe" } else { "front" });
    let built = nawa(&["build", "selfhost/module.nw", "-o", front.to_str().unwrap()], None);
    assert!(built.status.success(), "{}", text(&built.stderr));
    check(Some(&front), &folder);
    for name in PROGRAMS {
        let program = folder.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
        let built = nawa(&["build", &format!("tests/callbacks/{name}.nw"), "-o", program.to_str().unwrap()], Some(&front));
        assert!(built.status.success(), "{}", text(&built.stderr));
        let ran = Command::new(&program).env("NAWA_GC_STRESS", "1").output().unwrap();
        assert!(ran.status.success(), "{name}: {}", text(&ran.stderr));
        assert_eq!(text(&ran.stdout), wanted(name), "built, {name}: {}", text(&ran.stderr));
    }
    let _ = std::fs::remove_dir_all(&folder);
}
