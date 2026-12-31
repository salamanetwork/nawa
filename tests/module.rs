// EXPERIMENTAL (proof of concept): the front end in Nawa writes a NIR module
// (selfhost/module.nw) and the VM in Rust runs it (src/module.rs). For every
// program of the project it must do exactly what "nawa program.nw" does, and
// with "test" blocks what "nawa test program.nw" does.
mod common;

use common::what_is_said;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn nawa(words: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nawa"))
        .args(words)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn said(output: &Output) -> (Option<i32>, String, String) {
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).replace('\r', ""),
        String::from_utf8_lossy(&output.stderr).replace('\r', ""),
    )
}

fn nawa_files(folder: &str) -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files: Vec<PathBuf> = std::fs::read_dir(root.join(folder)).unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "nw"))
        .map(|path| path.strip_prefix(root).unwrap().to_path_buf())
        .collect();
    files.sort();
    files
}

// Writes the module of "file". None: the program has a mistake, which must be
// the one "nawa" reports. Every feature it uses is carried: "not yet" fails
fn written(file: &str, module: &str) -> Option<()> {
    let made = nawa(&["selfhost/module.nw", "lib/Nawa", file, module]);
    if made.status.success() {
        return Some(());
    }
    let (_, _, why) = said(&made);
    let (status, printed, direct) = said(&nawa(&[file]));
    assert!(status != Some(0) && printed.is_empty(), "{file}: {status:?} {printed}");
    assert_eq!(what_is_said(&why), what_is_said(&direct), "{file}");
    None
}

#[test]
fn a_module_runs_as_the_program_does() {
    let module = std::env::temp_dir().join(format!("nawa-module-{}.nwm", std::process::id()));
    let module = module.to_str().unwrap();

    // The demonstration: the same output, and the mistake at the same line
    let demo = "examples/module_poc/poc.nw";
    written(demo, module).expect("the demonstration program is taken");
    let ran = said(&nawa(&["run-module", "--sources", ".", module]));
    assert_eq!(ran, said(&nawa(&[demo])));
    // Without a folder that was allowed, the place is told and no line is shown
    let bare = said(&nawa(&["run-module", module])).2;
    assert!(bare.contains("poc.nw:27") && !bare.contains("27 |"), "{bare}");
    assert!(ran.1.contains("95: excellent"), "{}", ran.1);
    assert!(ran.2.contains("poc.nw:27:5: error: division by zero"), "{}", ran.2);
    assert!(ran.2.contains("at main (examples/module_poc/poc.nw:39)"), "{}", ran.2);

    // One program for each group of features
    for file in nawa_files("tests/modules") {
        let file = file.to_str().unwrap().replace('\\', "/");
        written(&file, module).unwrap_or_else(|| panic!("{file} has a mistake"));
        assert_eq!(said(&nawa(&["run-module", "--sources", ".", module])), said(&nawa(&[&file])), "{file}");
    }

    // Every small program of the project that a module can carry
    let mut same = 0;
    for folder in ["examples", "tests/baseline", "tests/reuse", "tests/identity"] {
        for file in nawa_files(folder) {
            let file = file.to_str().unwrap().replace('\\', "/");
            let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(&file));
            let text = text.unwrap();
            // Programs that read the clock or chance cannot be compared
            if !text.contains("function main") || text.contains("Time.") || text.contains("Random.") {
                continue;
            }
            if written(&file, module).is_some() {
                assert_eq!(said(&nawa(&["run-module", "--sources", ".", module])), said(&nawa(&[&file])), "{file}");
                same += 1;
            }
        }
    }
    assert!(same >= 40, "only {same} programs were compared");

    // "test" blocks
    let mut tested = 0;
    for folder in ["examples", "tests/modules", "tests/baseline"] {
        for file in nawa_files(folder) {
            let file = file.to_str().unwrap().replace('\\', "/");
            let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(&file));
            if !text.unwrap().lines().any(|line| line.starts_with("test \"")) {
                continue;
            }
            let made = nawa(&["selfhost/module.nw", "lib/Nawa", &file, module, "test"]);
            assert!(made.status.success(), "{file}: {}", said(&made).2);
            assert_eq!(said(&nawa(&["run-module", "--test", "--sources", ".", module])), said(&nawa(&["test", &file])),
                       "{file}");
            tested += 1;
        }
    }
    assert!(tested >= 1);
    let _ = std::fs::remove_file(module);
}
