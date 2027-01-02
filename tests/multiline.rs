// Long lines broken over several lines. tests/newfront/multiline.nw and
// multiline_oneline.nw are one program written both ways: they give the same
// module (source locations apart) and say the same on the VM and built, with LF
// and with CRLF. Then contract failures, the reports of broken input and the
// REPL. What needs only the VM and the legacy front end runs everywhere; the
// front end written in Nawa and built programs need clang (NAWA_REQUIRE_CLANG
// makes its absence a failure).
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::OnceLock;

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace('\r', "")
}

fn said(out: Output) -> (Option<i32>, String, String) {
    (out.status.code(), text(&out.stdout), text(&out.stderr))
}

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("nawa-multiline-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

// The front end written in Nawa, built once; None where there is no clang
fn front() -> Option<&'static Path> {
    static FRONT: OnceLock<Option<PathBuf>> = OnceLock::new();
    FRONT.get_or_init(|| {
        let clang = std::env::var("NAWA_CLANG").unwrap_or_else(|_| "clang".into());
        if Command::new(clang).arg("--version").output().is_err() {
            assert!(std::env::var_os("NAWA_REQUIRE_CLANG").is_none(), "clang is needed");
            eprintln!("no clang: the parts that need it are skipped");
            return None;
        }
        let at = scratch("front").join(format!("nawa-front{}", std::env::consts::EXE_SUFFIX));
        let built = Command::new(env!("CARGO_BIN_EXE_nawa"))
            .args(["--legacy-front", "build", "selfhost/module.nw", "-o"]).arg(&at)
            .current_dir(root()).output().unwrap();
        assert!(built.status.success(), "{}", text(&built.stderr));
        Some(at)
    }).as_deref()
}

// "nawa words" in "folder": with the given front end, or the legacy one
fn nawa(front: Option<&Path>, folder: &Path, words: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_nawa"));
    command.current_dir(folder).env("NAWA_LIBRARY", root().join("lib/Nawa"));
    match front {
        Some(front) => command.env("NAWA_FRONT", front),
        None => command.arg("--legacy-front"),
    };
    command.args(words);
    command
}

fn fronts() -> Vec<Option<&'static Path>> {
    let mut all = vec![None];
    all.extend(front().map(Some));
    all
}

// "name<digits>_" of the variables and classes the compiler makes, and
// "function value at line <digits>": the digits are a line number
fn without_line_in_name(name: &str) -> String {
    const LAMBDA: &str = "function value at line ";
    let digits = |s: &str| s.chars().take_while(char::is_ascii_digit).count();
    let mut out = String::new();
    let mut rest = name;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix(LAMBDA) {
            out.push_str(LAMBDA);
            out.push('N');
            rest = &after[digits(after)..];
        } else if let Some(after) = rest.strip_prefix('#') {
            // "#map12_30", "#anonymous12_30"; "add#0" (a copy) has no letters
            let word = after.chars().take_while(char::is_ascii_alphabetic).count();
            let number = digits(&after[word..]);
            out.push('#');
            out.push_str(&after[..word]);
            if word > 0 && number > 0 && after[word + number..].starts_with('_') {
                out.push('N');
            } else {
                out.push_str(&after[word..word + number]);
            }
            rest = &after[word + number..];
        } else {
            let one = rest.chars().next().unwrap();
            out.push(one);
            rest = &rest[one.len_utf8()..];
        }
    }
    out
}

// The module without what only tells where the source was. Record by record:
// the line field of "i" and "end", and line numbers inside names the compiler
// made. Written values, test names and file paths are left exactly as they are,
// and so is every number that is not a location
fn without_locations(module: &str) -> String {
    let mut out = String::new();
    for line in module.lines() {
        let mut fields: Vec<String> = line.split('\t').map(str::to_string).collect();
        // Which fields hold names or types
        let names = match (fields[0].as_str(), fields.get(3).map(String::as_str)) {
            ("file" | "test", _) => 0..0,
            ("i", Some("const")) => 0..0,
            ("i", _) => 4..fields.len(),
            ("end", _) if fields.get(2).map(String::as_str) == Some("invoke") => 4..fields.len().min(5),
            ("end", _) => 0..0,
            _ => 1..fields.len(),
        };
        for at in names {
            fields[at] = without_line_in_name(&fields[at]);
        }
        if matches!(fields[0].as_str(), "i" | "end") && fields.len() > 1 {
            fields[1] = "N".into();
        }
        out.push_str(&fields.join("\t"));
        out.push('\n');
    }
    out
}

#[test]
fn only_locations_are_left_out_of_a_module() {
    let same = |a: &str, b: &str| without_locations(a) == without_locations(b);
    // Locations
    assert!(same("i\t3\t1\tload\t0", "i\t9\t1\tload\t0"));
    assert!(same("end\t3\tret\t-", "end\t4\tret\t-"));
    assert!(same("local\t#map12_30\tmap", "local\t#map19_30\tmap"));
    assert!(same("shown\tfunction value at line 3", "shown\tfunction value at line 8"));
    assert!(same("i\t1\t0\tnew\t#anonymous4_7", "i\t1\t0\tnew\t#anonymous9_7"));
    // What a program means
    for (a, b) in [
        ("i\t1\t0\tconst\tstr\tfunction value at line 3", "i\t1\t0\tconst\tstr\tfunction value at line 8"),
        ("i\t1\t0\tconst\tstr\t#map12_30", "i\t1\t0\tconst\tstr\t#map19_30"),
        ("i\t1\t0\tconst\ti64\t3", "i\t1\t0\tconst\ti64\t4"),
        ("i\t1\t1\tload\t0", "i\t1\t2\tload\t0"),
        ("i\t1\t0\tcall\tadd#0\t1", "i\t1\t0\tcall\tadd#1\t1"),
        ("i\t1\t0\tcall\tline 1\t1", "i\t1\t0\tcall\tline 2\t1"),
        ("end\t1\tjump\t1", "end\t1\tjump\t2"),
        ("end\t1\tbranch\t0\t1\t2", "end\t1\tbranch\t0\t2\t1"),
        ("local\tline2\ti64", "local\tline3\ti64"),
        ("test\t@script|0\tline 1", "test\t@script|0\tline 2"),
        ("i\t1\t0\tbinary\tadd\t0\t1", "i\t1\t0\tbinary\tsub\t0\t1"),
    ] {
        assert!(!same(a, b), "{a} / {b}");
    }
}

fn newfront_file(name: &str) -> String {
    std::fs::read_to_string(root().join("tests/newfront").join(name)).unwrap().replace('\r', "")
}

// The same program in three layouts, on the VM and built. It leaves ";" out,
// which only the front end written in Nawa reads: without clang there is no
// such front end here, and nothing to run
#[test]
fn a_program_says_the_same_on_one_line_and_on_many() {
    let one = newfront_file("multiline_oneline.nw");
    let many = newfront_file("multiline.nw");
    let wanted = newfront_file("multiline.expected");
    // 125 is the formatting target, not a limit of the language: the one-line
    // program is far past it, and in the other only the long name is
    assert!(one.lines().any(|l| l.chars().count() > 125));
    for line in many.lines().filter(|l| l.chars().count() > 125) {
        assert!(line.contains("total_force_with_a_very_long_descriptive_identifier"), "{line}");
    }

    let Some(front) = front() else { return };
    let scratch = scratch("same");
    let mut modules = Vec::new();
    for (kind, source) in [("one", one.clone()), ("many", many.clone()), ("crlf", many.replace('\n', "\r\n"))] {
        let folder = scratch.join(kind);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("p.nw"), source).unwrap();
        let good = (Some(0), wanted.clone(), String::new());
        for checked in [false, true] {
            let mut on_vm = nawa(Some(front), &folder, &["p.nw"]);
            if checked {
                on_vm.env("NAWA_CHECK_MEMORY", "1");
            }
            assert_eq!(said(on_vm.output().unwrap()), good, "{kind} on the VM, checked {checked}");
            let mut words = vec!["build", "p.nw", "-o", "p.exe"];
            if checked {
                words.push("--check-memory");
            }
            let built = nawa(Some(front), &folder, &words).output().unwrap();
            assert!(built.status.success(), "{}", text(&built.stderr));
            let run = Command::new(folder.join("p.exe")).output().unwrap();
            assert_eq!(said(run), good, "{kind} built, checked {checked}");
        }
        let made = Command::new(front).arg(root().join("lib/Nawa")).args(["p.nw", "p.nwm"])
            .current_dir(&folder).output().unwrap();
        assert!(made.status.success(), "{kind}: {}{}", text(&made.stdout), text(&made.stderr));
        modules.push(without_locations(&std::fs::read_to_string(folder.join("p.nwm")).unwrap()));
    }
    assert!(modules[0] == modules[1], "one line and many lines give different modules");
    assert!(modules[1] == modules[2], "CRLF changes the module");
    let _ = std::fs::remove_dir_all(&scratch);
}

// What a report says, without where: what follows "error: "
fn mistake(report: &str) -> String {
    let first = report.lines().next().unwrap_or("");
    first.split_once("error: ").map_or(first, |(_, said)| said).to_string()
}

// A contract that fails says the same, however its condition is written, on the
// VM and built
#[test]
fn a_contract_fails_the_same_way_in_every_layout() {
    let program = |condition: &str| {
        format!("function half(n as Int) as Int\n    requires {condition}\n    return n / 2;\nend\n\
                 function main()\n    var x = half(-1);\nend\n")
    };
    let scratch = scratch("contract");
    let mut reports = Vec::new();
    for condition in ["n >= 0 and n < 10", "\n        n >= 0\n        and n < 10"] {
        std::fs::write(scratch.join("c.nw"), program(condition)).unwrap();
        for front in fronts() {
            let (code, _, err) = said(nawa(front, &scratch, &["c.nw"]).output().unwrap());
            reports.push((code, mistake(&err)));
        }
        if let Some(front) = front() {
            let built = nawa(Some(front), &scratch, &["build", "c.nw", "-o", "c.exe"]).output().unwrap();
            assert!(built.status.success(), "{}", text(&built.stderr));
            let (code, _, err) = said(Command::new(scratch.join("c.exe")).output().unwrap());
            reports.push((code, mistake(&err)));
        }
    }
    let (code, what) = &reports[0];
    assert!(*code != Some(0) && what.contains("requires"), "{code:?} {what}");
    assert!(reports.iter().all(|r| r == &reports[0]), "{reports:#?}");
    let _ = std::fs::remove_dir_all(&scratch);
}

fn refused(front: Option<&Path>, scratch: &Path, source: &str) -> String {
    std::fs::write(scratch.join("w.nw"), source).unwrap();
    let (code, _, err) = said(nawa(front, scratch, &["w.nw"]).output().unwrap());
    assert!(code != Some(0), "{source}\n{err}");
    err
}

// Broken input: the report names the line and column where it went wrong, and
// offers only the advice that the text around it calls for
#[test]
fn broken_input_is_reported_where_it_is() {
    let scratch = scratch("broken");
    let both = [
        ("function main()\n    var a = 1\n        + 2\n        *\n        ;\nend\n", "w.nw:5:9: error: expected an expression"),
        ("function main()\n    var a = max(\n        1,\n        2\n    ;\nend\n", "w.nw:5:5: error: expected ')'"),
        ("function main()\n    var a = [\n        1,\n        2\n", "expected ']'"),
        ("function main()\n    var a = 1\n        +\n        * 2;\nend\n", "w.nw:4:9: error: expected an expression"),
        ("function main()\n    var a = 1\n        + ;\nend\n", "w.nw:3:11: error: expected an expression"),
        ("function main()\n    var s = \"a\n    b\";\nend\n", "w.nw:2:13: error: unterminated string"),
        ("function main()\n    if true then\n    else\n        if true then\n        end\n", "expected 'end'"),
    ];
    for front in fronts() {
        for (source, wanted) in both {
            let err = refused(front, &scratch, source);
            assert!(err.contains(wanted), "{source}\n{err}");
        }
        std::fs::write(scratch.join("p.nw"), "import Nawa.IO;\nfunction main()\n    var b = 2;\n    var a = 1\n        +\n        + b;\n    \
                       echo! a;\n    echo! + b;\n    echo! +b * + 3 ** +2;\nend\n").unwrap();
        assert_eq!(said(nawa(front, &scratch, &["p.nw"]).output().unwrap()), (Some(0), "3\n2\n18\n".into(), String::new()));
        // A nested "if" that is meant is not a mistake
        std::fs::write(scratch.join("n.nw"), "import Nawa.IO;\nfunction main()\n    if true then\n    else\n        if true then\n        \
                       end\n    end\n    echo! 1;\nend\n").unwrap();
        assert_eq!(said(nawa(front, &scratch, &["n.nw"]).output().unwrap()), (Some(0), "1\n".into(), String::new()));
    }
    let Some(front) = front() else { return };
    // Advice the front end written in Nawa adds: (source, said, not said)
    let advised = [
        ("function main()\n    var x = 1;\n    var y = move\n        x;\nend\n", "written on the same line", "throws"),
        ("import Nawa.Types.*;\nfunction main()\n    var b = owned\n        Buffer of Int32(4);\nend\n",
         "'owned' and 'Buffer' on one line", "throws"),
        ("function f() as Int throws\n    Error\n    return 1;\nend\nfunction main()\nend\n",
         "after 'throws', the first error is written on the same line", "owned"),
    ];
    for (source, wanted, other) in advised {
        let err = refused(Some(front), &scratch, source);
        assert!(err.contains(wanted) && !err.contains(other), "{source}\n{err}");
    }
    // The same names with nothing split get no such advice
    for source in [
        "class K\nend\nfunction main()\n    var k = K;\nend\n",
        "function main()\n    var k = Buffer of Int(1);\nend\n",
        "function main()\n    var y = move;\nend\n",
    ] {
        let err = refused(Some(front), &scratch, source);
        assert!(!err.contains("same line") && !err.contains("on one line") && !err.contains("throws"), "{err}");
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

// The REPL asks for the next line while something is open: a bracket, a block,
// a """ string, a block comment. Each input runs once
#[test]
fn the_repl_reads_an_input_over_several_lines() {
    let scratch = scratch("repl");
    let typed = "var n = 0\nn = n\n+ 1\nvar total = (\n    n\n    + 200\n)\ntotal\n\
                 var s = \"\"\"\n    two\n    lines\n    \"\"\"\ns\nvar w = 1 /*\n*/ + 1\nw\n\
                 function f(\n    a as Int\n) as Int\n    return a\n        + 100;\nend\nf(\n    3\n)\nn\n";
    for front in fronts() {
        let mut repl = nawa(front, &scratch, &[])
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())
            .spawn().unwrap();
        repl.stdin.take().unwrap().write_all(typed.as_bytes()).unwrap();
        let (code, out, err) = said(repl.wait_with_output().unwrap());
        assert_eq!(code, Some(0), "{out}{err}");
        // "+ 1" alone on its line is its own input (unary plus): the line before
        // it was complete, so "n" stays 0. Everything after it goes on as typed
        assert!(!out.contains("error"), "{out}");
        let results: Vec<&str> = out.lines()
            .filter_map(|l| l.rsplit(' ').next())
            .filter(|l| ["1", "200", "two", "lines", "2", "103", "0"].contains(l))
            .collect();
        assert_eq!(results, ["1", "200", "two", "lines", "2", "103", "0"], "front {front:?}: {out}");
    }

    let _ = std::fs::remove_dir_all(&scratch);
}
