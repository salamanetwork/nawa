// How the memory models work together: managed, owned, borrowed and manual.
// Each program of tests/memory runs on the VM and built, with and without the
// run time checks, and built under GC stress: it says the same every time.
// refused.txt holds the ways between the models that do not exist. Needs clang.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace('\r', "")
}

fn said(out: Output) -> (Option<i32>, String, String) {
    (out.status.code(), text(&out.stdout), text(&out.stderr))
}

#[test]
fn the_memory_models_work_together() {
    let nawa = env!("CARGO_BIN_EXE_nawa");
    let clang = std::env::var("NAWA_CLANG").unwrap_or_else(|_| "clang".into());
    if Command::new(clang).arg("--version").output().is_err() {
        assert!(std::env::var_os("NAWA_REQUIRE_CLANG").is_none(), "clang is needed");
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let scratch = std::env::temp_dir().join(format!("nawa-memory-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    let front: PathBuf = scratch.join(format!("nawa-front{}", std::env::consts::EXE_SUFFIX));
    let built = Command::new(nawa).args(["--legacy-front", "build", "selfhost/module.nw", "-o"]).arg(&front)
        .current_dir(root).output().unwrap();
    assert!(built.status.success(), "{}", text(&built.stderr));

    let command = |at: &Path, words: &[&str]| {
        let mut command = Command::new(nawa);
        command.args(words).current_dir(at)
            .env("NAWA_FRONT", &front).env("NAWA_LIBRARY", root.join("lib/Nawa"));
        command
    };

    // Manual memory is for built programs only, so "manual" has no VM run
    for name in ["managed", "owned", "borrowed", "tasks", "manual"] {
        let source = format!("tests/memory/{name}.nw");
        let wanted = std::fs::read_to_string(root.join(format!("tests/memory/{name}.expected")))
            .unwrap().replace('\r', "");
        let good = (Some(0), wanted, String::new());
        for checked in [false, true] {
            if name != "manual" {
                let mut on_vm = command(root, &[&source]);
                if checked {
                    on_vm.env("NAWA_CHECK_MEMORY", "1");
                }
                assert_eq!(said(on_vm.output().unwrap()), good, "{name} on the VM, checked {checked}");
            }
            let program = scratch.join(format!("{name}{checked}{}", std::env::consts::EXE_SUFFIX));
            let mut words = vec!["build", &source, "-o", program.to_str().unwrap()];
            if checked {
                words.push("--check-memory");
            }
            let built = command(root, &words).output().unwrap();
            assert!(built.status.success(), "{}", text(&built.stderr));
            for stress in [false, true] {
                let mut run = Command::new(&program);
                if stress {
                    run.env("NAWA_GC_STRESS", "1");
                }
                assert_eq!(said(run.output().unwrap()), good, "{name}, checked {checked}, stress {stress}");
            }
        }
    }

    // Using freed manual memory is the author's error. The checked program stops
    // with a report while the block is still held, inside a task too. Without
    // the check the value is undefined, so nothing is said about it here
    let program = scratch.join(format!("freed{}", std::env::consts::EXE_SUFFIX));
    let built = command(root, &["build", "tests/memory/freed_task.nw", "--check-memory", "-o",
                                program.to_str().unwrap()]).output().unwrap();
    assert!(built.status.success(), "{}", text(&built.stderr));
    let (code, out, err) = said(Command::new(&program).output().unwrap());
    assert!(code != Some(0) && out.is_empty() && err.contains("use after free"), "{out}\n{err}");

    for case in include_str!("memory/refused.txt").replace("\r\n", "\n").split("---\n") {
        let wanted = case.lines().next().unwrap().trim_start_matches("// ");
        std::fs::write(scratch.join("wrong.nw"), case).unwrap();
        let (code, _, err) = said(command(&scratch, &["wrong.nw"]).output().unwrap());
        assert!(code != Some(0) && err.contains(wanted), "{case}\n{err}");
    }

    // The REPL, failure after failure: tasks that are blocked while they hold a
    // buffer are ended with the input that fails, and their buffers are released
    let mut typed = String::from(
        "function holder(c as Channel of Int) as Void\n    var b = owned Buffer of Int32(4);\n    \
         b[0] = c.receive() ?? -1;\nend\n\
         function fail(c as Channel of Int) as Int\n    spawn holder(c);\n    var t = spawn holder(c);\n    \
         var mine = owned Buffer of Int32(4);\n    return 1 / 0;\nend\n\
         function stuck(c as Channel of Int)\n    spawn holder(c);\n    var mine = owned Buffer of Int32(4);\n    \
         c.send(1);\n    c.send(2);\n    c.send(3);\nend\n");
    for number in 0..20 {
        typed.push_str(&format!(
            "var c{number} = new Channel of Int()\nfail(c{number})\nstuck(c{number})\n"));
    }
    typed.push_str("Memory.owned()\n");
    let mut child = command(&scratch, &[])
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(typed.as_bytes()).unwrap();
    let (code, out, err) = said(child.wait_with_output().unwrap());
    let all = out.clone() + &err;
    assert_eq!(code, Some(0), "{all}");
    assert!(out.ends_with("> 0\n> \n"), "{all}");
    assert_eq!((all.matches("division by zero").count(), all.matches("deadlock").count()), (20, 20), "{all}");

    let _ = std::fs::remove_dir_all(&scratch);
}
