// The run time checks of "--check-memory", from one end to the other. They
// exist to catch a mistake of the compiler, and a correct compiler refuses
// every program that would set them off. So this test builds a second front end
// whose ownership rules report nothing, compiles the programs of tests/faults
// with it, and runs them on the VM and built. The faulty front end exists only
// in a scratch folder while the test runs: "nawa" has no switch that turns the
// rules off. Needs clang.
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

// The one place where the ownership pass records a mistake
const RECORD: &str = "self.mistake = \"line ${self.line}: ${message}\";";

// Each program, the line its report points at, and the words of the report
const FAULTS: [(&str, u32, &str); 5] = [
    ("use_after_move", 11, "this buffer was moved or released"),
    ("move_twice", 11, "this buffer was moved or released"),
    ("move_borrowed", 11, "this buffer is moved while it is borrowed"),
    ("release_borrowed", 11, "this buffer is released while it is borrowed"),
    ("conflict", 8, "conflicting borrows of this buffer"),
];

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace('\r', "")
}

#[test]
fn a_broken_rule_is_reported_while_the_program_runs() {
    let nawa = env!("CARGO_BIN_EXE_nawa");
    let clang = std::env::var("NAWA_CLANG").unwrap_or_else(|_| "clang".into());
    if Command::new(clang).arg("--version").output().is_err() {
        assert!(std::env::var_os("NAWA_REQUIRE_CLANG").is_none(), "clang is needed");
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let scratch = std::env::temp_dir().join(format!("nawa-faults-{}", std::process::id()));
    let sources = scratch.join("selfhost");
    std::fs::create_dir_all(&sources).unwrap();
    for entry in std::fs::read_dir(root.join("selfhost")).unwrap() {
        let path = entry.unwrap().path();
        std::fs::copy(&path, sources.join(path.file_name().unwrap())).unwrap();
    }
    let pass = sources.join("Owned.nw");
    let rules = std::fs::read_to_string(&pass).unwrap();
    assert_eq!(rules.matches(RECORD).count(), 1, "the fault must still have one place to go");
    std::fs::write(&pass, rules.replace(RECORD, "")).unwrap();

    let exe = |name: &str| scratch.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    let front: PathBuf = exe("nawa-front");
    let built = Command::new(nawa)
        .args(["--legacy-front", "build"]).arg(sources.join("module.nw")).arg("-o").arg(&front)
        .current_dir(root).env("NAWA_LIBRARY", root.join("lib/Nawa"))
        .output().unwrap();
    assert!(built.status.success(), "{}", text(&built.stderr));

    let run = |words: &[&str], checked: bool| -> Output {
        let mut command = Command::new(nawa);
        command.args(words).current_dir(root.join("tests/faults"))
            .env("NAWA_FRONT", &front).env("NAWA_LIBRARY", root.join("lib/Nawa"))
            .env_remove("NAWA_CHECK_MEMORY");
        if checked {
            command.env("NAWA_CHECK_MEMORY", "1");
        }
        command.output().unwrap()
    };
    let build = |name: &str, out: &Path, more: &[&str]| {
        let source = format!("{name}.nw");
        let mut words = vec!["build", &source, "-o", out.to_str().unwrap()];
        words.extend(more);
        let done = run(&words, false);
        assert!(done.status.success(), "{name}: {}", text(&done.stderr));
    };

    for (name, line, said) in FAULTS {
        let source = format!("{name}.nw");
        let program = exe(name);
        build(name, &program, &["--check-memory"]);
        for out in [run(&[&source], true), Command::new(&program).output().unwrap()] {
            let report = text(&out.stderr);
            assert_eq!(out.status.code(), Some(1), "{name}: {report}");
            assert!(report.contains(&format!("{source}:{line}:")) && report.contains(said), "{name}: {report}");
        }
    }

    // A leak is reported when the program ends well; it still ends with 0
    let program = exe("leak");
    build("leak", &program, &["--check-memory"]);
    for out in [run(&["leak.nw"], true), Command::new(&program).output().unwrap()] {
        assert_eq!((out.status.code(), text(&out.stdout)), (Some(0), "done\n".into()));
        assert_eq!(text(&out.stderr), "memory leak: 1 owned buffers were never released\n");
    }

    // The checks are in the checked program and nowhere else
    let ir = |out: &str, more: &[&str]| {
        let out = scratch.join(out);
        build("move_borrowed", &out, more);
        std::fs::read_to_string(out).unwrap()
    };
    let checked = ir("checked.ll", &["--emit-llvm", "--check-memory"]);
    let plain = ir("plain.ll", &["--emit-llvm"]);
    for call in ["moving", "lend", "back"] {
        assert!(checked.contains(&format!("call void @nawa_rt_checked_owned_{call}(")), "{call}");
        assert!(!plain.lines().any(|l| l.contains("call ") && l.contains(&format!("owned_{call}("))), "{call}");
    }
    let program = exe("plain");
    build("leak", &program, &[]);
    let out = Command::new(&program).output().unwrap();
    assert_eq!((out.status.code(), text(&out.stderr)), (Some(0), String::new()));

    let _ = std::fs::remove_dir_all(&scratch);
}
