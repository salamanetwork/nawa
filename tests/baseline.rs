// What programs must do, written down by hand in tests/baseline: for each
// "name.nw" the file "name.expected" holds what it prints, and then, when it
// must stop with an error, a line "error: <message>". Both the VM and the
// native program are held to it, so a mistake that both compilers share is seen
// here too.
use std::path::Path;
use std::process::{Command, Output};

// What a run printed, then its error message without the file and the line
fn told(run: &Output) -> String {
    let mut said = String::from_utf8_lossy(&run.stdout).replace("\r\n", "\n");
    let errors = String::from_utf8_lossy(&run.stderr);
    if let Some(first) = errors.lines().next() {
        let message = first.split_once("error: ").map_or(first, |(_, message)| message);
        said.push_str(&format!("error: {message}\n"));
    }
    said
}

// The program the language is tried on (examples/netaudit): what it reports for
// its sample files, and its exit codes, on the VM and as a native program
#[test]
fn netaudit_reports_the_same_on_the_vm_and_native() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/netaudit");
    let nawa = env!("CARGO_BIN_EXE_nawa");
    let expected = std::fs::read_to_string(folder.join("fixtures/site.expected.json"))
        .unwrap()
        .replace("\r\n", "\n");
    let built = std::env::temp_dir().join(format!(
        "nawa-netaudit-{}{}",
        std::process::id(),
        std::env::consts::EXE_SUFFIX
    ));
    let made = Command::new(nawa)
        .current_dir(&folder)
        .arg("build").arg("netaudit.nw").arg("-o").arg(&built)
        .output().unwrap();
    let said = String::from_utf8_lossy(&made.stderr);
    let native = !said.contains("cannot run 'clang'")
        || std::env::var_os("NAWA_REQUIRE_CLANG").is_some();
    if native {
        assert!(made.status.success(), "{said}");
    }
    let mut ways = vec![(Path::new(nawa), Some("netaudit.nw"))];
    if native {
        ways.push((built.as_path(), None));
    }
    for (program, script) in ways {
        let run = |files: &[&str]| {
            Command::new(program)
                .current_dir(&folder)
                .args(script)
                .args(files)
                .output().unwrap()
        };
        let found = run(&["fixtures/site.conf"]);
        assert_eq!(found.status.code(), Some(1));
        assert_eq!(String::from_utf8_lossy(&found.stdout).replace("\r\n", "\n"), expected);
        assert_eq!(run(&["fixtures/clean.conf"]).status.code(), Some(0));
        let missing = run(&["fixtures/none.conf"]);
        assert_eq!(missing.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&missing.stderr).contains("cannot read fixtures/none.conf"));
    }
    let _ = std::fs::remove_file(&built);
}

#[test]
fn every_program_does_what_is_written_down() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/baseline");
    let nawa = env!("CARGO_BIN_EXE_nawa");
    let scratch = std::env::temp_dir().join(format!("nawa-baseline-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    let mut programs: Vec<_> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "nw"))
        .collect();
    programs.sort();
    assert!(programs.len() >= 14);
    let mut wrong = String::new();
    for program in programs {
        let expected = std::fs::read_to_string(program.with_extension("expected"))
            .unwrap()
            .replace("\r\n", "\n");
        let ran = Command::new(nawa).arg(&program).output().unwrap();
        if told(&ran) != expected {
            wrong.push_str(&format!("VM {}:\n{}", program.display(), told(&ran)));
        }
        let built = scratch.join(if cfg!(windows) { "program.exe" } else { "program" });
        let made = Command::new(nawa)
            .arg("build").arg(&program).arg("-o").arg(&built)
            .output().unwrap();
        let said = String::from_utf8_lossy(&made.stderr);
        // Without clang only the VM is checked, but never on CI
        if said.contains("cannot run 'clang'") && std::env::var_os("NAWA_REQUIRE_CLANG").is_none() {
            continue;
        }
        assert!(made.status.success(), "{said}");
        let ran = Command::new(&built).output().unwrap();
        if told(&ran) != expected {
            wrong.push_str(&format!("native {}:\n{}", program.display(), told(&ran)));
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    assert!(wrong.is_empty(), "{wrong}");
}
