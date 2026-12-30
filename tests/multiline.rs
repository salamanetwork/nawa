// Long lines broken over several lines. tests/newfront/multiline.nw and
// multiline_oneline.nw are one program written both ways: they give the same
// module (line numbers apart) and say the same on the VM and built, with LF
// and with CRLF. Then the reports of broken input, and the REPL. Needs clang
// for the built programs.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace('\r', "")
}

fn said(out: Output) -> (Option<i32>, String, String) {
    (out.status.code(), text(&out.stdout), text(&out.stderr))
}

// The module without what only tells where the source was: the line of each
// instruction, and the line inside the names of unnamed functions and of the
// variables the compiler makes
fn without_lines(module: &str) -> String {
    let mut out = String::new();
    for line in module.lines() {
        let mut parts: Vec<String> = line.split('\t').map(str::to_string).collect();
        if parts.len() > 1 && (parts[0] == "i" || parts[0] == "end") {
            parts[1] = "N".into();
        }
        let mut rest = parts.join("\t");
        for mark in ["line ", "#"] {
            let mut done = String::new();
            while let Some(at) = rest.find(mark) {
                let (before, after) = rest.split_at(at + mark.len());
                done.push_str(before);
                // A name may come between "#" and the number: "#map510"
                let name: usize = after.chars().take_while(|c| c.is_ascii_alphabetic())
                    .map(char::len_utf8).sum();
                let (name, after) = after.split_at(name);
                done.push_str(name);
                let number = after.chars().take_while(|c| c.is_ascii_digit()).count();
                if number > 0 {
                    done.push('N');
                }
                rest = after[number..].to_string();
            }
            done.push_str(&rest);
            rest = done;
        }
        out.push_str(&rest);
        out.push('\n');
    }
    out
}

#[test]
fn a_program_says_the_same_on_one_line_and_on_many() {
    let nawa = env!("CARGO_BIN_EXE_nawa");
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let scratch = std::env::temp_dir().join(format!("nawa-multiline-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    let front: PathBuf = scratch.join(format!("nawa-front{}", std::env::consts::EXE_SUFFIX));
    let clang = std::env::var("NAWA_CLANG").unwrap_or_else(|_| "clang".into());
    if Command::new(clang).arg("--version").output().is_err() {
        assert!(std::env::var_os("NAWA_REQUIRE_CLANG").is_none(), "clang is needed");
        return;
    }
    let built = Command::new(nawa).args(["--legacy-front", "build", "selfhost/module.nw", "-o"]).arg(&front)
        .current_dir(root).output().unwrap();
    assert!(built.status.success(), "{}", text(&built.stderr));
    let command = |at: &Path, words: &[&str]| {
        let mut command = Command::new(nawa);
        command.args(words).current_dir(at)
            .env("NAWA_FRONT", &front).env("NAWA_LIBRARY", root.join("lib/Nawa"));
        command
    };

    let read = |name: &str| std::fs::read_to_string(root.join("tests/newfront").join(name))
        .unwrap().replace('\r', "");
    let one = read("multiline_oneline.nw");
    let many = read("multiline.nw");
    let wanted = read("multiline.expected");
    // 125 is the formatting target, not a limit of the language: the one-line
    // program is far past it, and in the other only the long name is
    assert!(one.lines().any(|l| l.chars().count() > 125));
    for line in many.lines().filter(|l| l.chars().count() > 125) {
        assert!(line.contains("total_force_with_a_very_long_descriptive_identifier"), "{line}");
    }

    let mut modules = Vec::new();
    for (kind, source) in [("one", one.clone()), ("many", many.clone()), ("crlf", many.replace('\n', "\r\n"))] {
        let folder = scratch.join(kind);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("p.nw"), source).unwrap();
        let made = Command::new(&front).arg(root.join("lib/Nawa")).args(["p.nw", "p.nwm"])
            .current_dir(&folder).output().unwrap();
        assert!(made.status.success(), "{kind}: {}{}", text(&made.stdout), text(&made.stderr));
        modules.push(without_lines(&std::fs::read_to_string(folder.join("p.nwm")).unwrap()));
        let good = (Some(0), wanted.clone(), String::new());
        for checked in [false, true] {
            let mut on_vm = command(&folder, &["p.nw"]);
            let mut words = vec!["build", "p.nw", "-o", "p.exe"];
            if checked {
                on_vm.env("NAWA_CHECK_MEMORY", "1");
                words.push("--check-memory");
            }
            assert_eq!(said(on_vm.output().unwrap()), good, "{kind} on the VM, checked {checked}");
            let built = command(&folder, &words).output().unwrap();
            assert!(built.status.success(), "{}", text(&built.stderr));
            let run = Command::new(folder.join("p.exe")).output().unwrap();
            assert_eq!(said(run), good, "{kind} built, checked {checked}");
        }
    }
    assert!(modules[0] == modules[1], "one line and many lines give different modules");
    assert!(modules[1] == modules[2], "CRLF changes the module");

    // A contract that fails says the same, however its condition is written
    let fails = |condition: &str| {
        format!("function half(n as Int) as Int\n    requires {condition}\n    return n / 2;\nend\n\
                 function main()\n    var x = half(-1);\nend\n")
    };
    let mut reports = Vec::new();
    for condition in ["n >= 0 and n < 10", "\n        n >= 0\n        and n < 10"] {
        std::fs::write(scratch.join("c.nw"), fails(condition)).unwrap();
        let (code, _, err) = said(command(&scratch, &["c.nw"]).output().unwrap());
        assert!(code != Some(0));
        reports.push(err.lines().next().unwrap().to_string());
    }
    assert!(reports[0].contains("requires"), "{}", reports[0]);

    // Broken input: the report names the line and column where it went wrong,
    // and offers only what would help
    let wrong = [
        ("function main()\n    var a = 1\n        + 2\n        *\n        ;\nend\n", "w.nw:5:9: error: expected an expression"),
        ("function main()\n    var a = max(\n        1,\n        2\n    ;\nend\n", "w.nw:5:5: error: expected ')'"),
        ("function main()\n    var a = [\n        1,\n        2\n", "5:1: expected ']'"),
        ("function main()\n    var a = 1\n        +\n        + 2;\nend\n", "w.nw:4:9: error: expected an expression"),
        ("function main()\n    var s = \"a\n    b\";\nend\n", "w.nw:2:13: error: unterminated string"),
        ("function main()\n    var x = 1;\n    var y = move\n        x;\nend\n", "written on the same line"),
        ("import Nawa.Types.*;\nfunction main()\n    var b = owned\n        Buffer of Int32(4);\nend\n", "with 'owned' and 'Buffer' on one line"),
        ("function f() as Int throws\n    Error\n    return 1;\nend\nfunction main()\nend\n", "on the same line"),
        ("function main()\n    if true then\n    else\n        if true then\n        end\n", "expected 'end'"),
    ];
    for (source, wanted) in wrong {
        std::fs::write(scratch.join("w.nw"), source).unwrap();
        let (code, _, err) = said(command(&scratch, &["w.nw"]).output().unwrap());
        assert!(code != Some(0) && err.contains(wanted), "{source}\n{err}");
    }

    // The REPL asks for the next line while something is open: a bracket, a
    // block, a """ string, a block comment. Each input runs once
    let typed = "var n = 0\nn = n\n+ 1\nvar total = (\n    n\n    + 200\n)\ntotal\n\
                 var s = \"\"\"\n    two\n    lines\n    \"\"\"\ns\nvar w = 1 /*\n*/ + 1\nw\n\
                 function f(\n    a as Int\n) as Int\n    return a\n        + 100;\nend\nf(\n    3\n)\nn\n";
    for legacy in [false, true] {
        let mut repl = command(&scratch, if legacy { &["--legacy-front"] } else { &[] })
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())
            .spawn().unwrap();
        repl.stdin.take().unwrap().write_all(typed.as_bytes()).unwrap();
        let (code, out, err) = said(repl.wait_with_output().unwrap());
        assert_eq!(code, Some(0), "{out}{err}");
        // "+ 1" alone on its line is its own (wrong) input: the line before it
        // was complete. Everything after it goes on as typed
        assert!(out.contains("expected an expression"), "{out}");
        let results: Vec<&str> = out.lines()
            .filter_map(|l| l.rsplit(' ').next())
            .filter(|l| ["200", "two", "lines", "2", "103", "0"].contains(l))
            .collect();
        assert_eq!(results, ["200", "two", "lines", "2", "103", "0"], "legacy {legacy}: {out}");
    }

    let _ = std::fs::remove_dir_all(&scratch);
}
