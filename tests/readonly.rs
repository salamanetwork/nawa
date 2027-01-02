// "import Nawa.ReadOnly;": views that read a collection and change nothing.
// The legacy front end needs no other tool; the front end written in Nawa and
// built programs need clang (NAWA_REQUIRE_CLANG makes its absence a failure).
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

// Maps with null values, and what a copy of one keeps
const PROGRAMS: [&str; 3] = ["views", "maps", "capability"];

fn wanted(name: &str) -> String {
    std::fs::read_to_string(root().join(format!("tests/readonly/{name}.expected"))).unwrap().replace('\r', "")
}

// The programs give the same words, and nothing changes a view
fn check(front: Option<&Path>, folder: &Path) {
    for name in PROGRAMS {
        let ran = nawa(&[&format!("tests/readonly/{name}.nw")], front);
        assert!(ran.status.success(), "{name}: {}", text(&ran.stderr));
        assert_eq!(text(&ran.stdout), wanted(name), "{name}: {}", text(&ran.stderr));
        assert_eq!(text(&ran.stderr), "", "{name}");
    }
    let refused = std::fs::read_to_string(root().join("tests/readonly/refused.txt")).unwrap().replace('\r', "");
    for case in refused.lines() {
        // "line, what the legacy front says, what the new one says" where they
        // differ; "allowed": the new front reads views with "for" and "[]"
        let mut fields = case.split('\t');
        let (line, mut said) = (fields.next().unwrap(), fields.next().unwrap());
        if let (Some(_), Some(newer)) = (front, fields.next()) {
            said = newer;
        }
        let file = folder.join("refused.nw");
        std::fs::write(&file, format!("import Nawa.ReadOnly;\nfunction main() as Void\n    var view = new ReadOnlyArray of Int([1]);\n    {line}\nend\n")).unwrap();
        let ran = nawa(&[file.to_str().unwrap()], front);
        if said == "allowed" {
            assert!(ran.status.success(), "{line}: {}", text(&ran.stderr));
        } else {
            assert!(!ran.status.success() && text(&ran.stderr).contains(said), "{line}: {}", text(&ran.stderr));
        }
    }
}

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("nawa-readonly-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn a_view_reads_and_does_not_change_on_the_vm() {
    let folder = scratch("vm");
    check(None, &folder);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_view_is_the_same_built_and_in_the_new_front() {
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
        let built = nawa(&["build", &format!("tests/readonly/{name}.nw"), "-o", program.to_str().unwrap()], Some(&front));
        assert!(built.status.success(), "{}", text(&built.stderr));
        let ran = Command::new(&program).env("NAWA_GC_STRESS", "1").output().unwrap();
        assert!(ran.status.success(), "{name}: {}", text(&ran.stderr));
        assert_eq!(text(&ran.stdout), wanted(name), "built, {name}: {}", text(&ran.stderr));
    }
    let _ = std::fs::remove_dir_all(&folder);
}
