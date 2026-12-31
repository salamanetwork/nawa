// Where mistakes are: exact lines, columns and underlines of the reports of the
// front end written in Nawa, and the line a failure at run time names, on the
// VM and built. Needs clang (NAWA_REQUIRE_CLANG makes its absence a failure).
use std::path::Path;
use std::path::PathBuf;
use std::process::{Command, Output};

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace('\r', "")
}

struct Tools {
    root: PathBuf,
    scratch: PathBuf,
    front: PathBuf,
}

impl Tools {
    fn nawa(&self, words: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_nawa")).args(words).current_dir(&self.scratch)
            .env("NAWA_FRONT", &self.front).env("NAWA_LIBRARY", self.root.join("lib/Nawa"))
            .output().unwrap()
    }

    fn write(&self, name: &str, source: &str) {
        let path = self.scratch.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, source).unwrap();
    }

    // What is said about "source", written to p.nw
    fn refused(&self, source: &str) -> String {
        self.write("p.nw", source);
        let out = self.nawa(&["p.nw"]);
        assert!(out.status.code() != Some(0), "{source}");
        text(&out.stderr)
    }
}

// The limits of places and SourceMap (selfhost/boundaries.nw), no clang needed
#[test]
fn places_and_the_source_map_keep_their_limits() {
    let out = Command::new(env!("CARGO_BIN_EXE_nawa"))
        .args(["--legacy-front", "test", "selfhost/boundaries.nw"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output().unwrap();
    assert!(out.status.success(), "{}{}", text(&out.stdout), text(&out.stderr));
    assert!(text(&out.stdout).contains("5 passed, 0 failed"), "{}", text(&out.stdout));
}

// The report: "p.nw:L:C: error: ..." and the lines it quotes with their marks
fn check(tools: &Tools, source: &str, wanted: &str) {
    let said = tools.refused(source);
    assert!(said.contains(wanted), "source:\n{source}\nwanted:\n{wanted}\nsaid:\n{said}");
}

#[test]
fn reports_point_at_what_is_wrong() {
    let clang = std::env::var("NAWA_CLANG").unwrap_or_else(|_| "clang".into());
    if Command::new(clang).arg("--version").output().is_err() {
        assert!(std::env::var_os("NAWA_REQUIRE_CLANG").is_none(), "clang is needed");
        return;
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let scratch = std::env::temp_dir().join(format!("nawa-locations-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    let front = scratch.join(format!("nawa-front{}", std::env::consts::EXE_SUFFIX));
    let built = Command::new(env!("CARGO_BIN_EXE_nawa"))
        .args(["--legacy-front", "build", "selfhost/module.nw", "-o"]).arg(&front)
        .current_dir(&root).output().unwrap();
    assert!(built.status.success(), "{}", text(&built.stderr));
    let t = Tools { root, scratch, front };

    // A name in the middle of a statement written over several lines
    check(&t, "function main()\n    var total =\n        10\n        + unknown;\nend\n",
          "p.nw:4:11: error: 'unknown' is not declared\n  |\n4 |         + unknown;\n  |           ^^^^^^^\n");
    // One argument of a call, and a named one
    check(&t, "function add(a as Int, b as Int) as Int\n    return a + b;\nend\nfunction main()\n    \
               var x = add(1,\n                \"two\");\nend\n",
          "p.nw:6:17: error: argument 'b' of 'add': expected Int, found String\n  |\n6 |                 \"two\");\n  |                 ^^^^^\n");
    check(&t, "function add(a as Int, b as Int) as Int\n    return a + b;\nend\nfunction main()\n    \
               var x = add(\n        b = true,\n        a = 1\n    );\nend\n",
          "p.nw:6:13: error:");
    // An expression over two lines is underlined on both
    check(&t, "function main()\n    var x = 1;\n    var y as Int =\n        x\n        * 1.5;\nend\n",
          "p.nw:4:9: error: both sides: expected Int, found Float\n  |\n4 |         x\n  |         ^\n5 |         * 1.5;\n  |         ^^^^^\n");
    // A member, a condition, an index
    check(&t, "function main()\n    var a as String? = null;\n    var n = 1\n        + a.length;\nend\n",
          "p.nw:4:11: error:");
    check(&t, "function main()\n    var n = 1;\n    if true\n        and n then\n    end\nend\n", "p.nw:3:8: error:");
    check(&t, "function main()\n    var a = [1];\n    var x = a[\n        \"0\"\n    ];\nend\n",
          "p.nw:4:9: error: index: expected Int, found String");
    // A contract
    check(&t, "function f(n as Int) as Int\n    requires\n        n\n        + 1\n    return n;\nend\nfunction main()\nend\n",
          "p.nw:3:9: error:");
    // Arabic and a supplementary character before it: a column counts code points
    check(&t, "function main()\n    var s = \"مرحبا 😀\"; var t = s + missing;\nend\n",
          "p.nw:2:36: error: 'missing' is not declared\n");
    // A tab is one column, and stays a tab under the line. CRLF and a byte order mark change nothing
    check(&t, "\u{feff}function main()\r\n\tvar t = 1\r\n\t\t+ missing;\r\nend\r\n",
          "p.nw:3:5: error: 'missing' is not declared\n  |\n3 | \t\t+ missing;\n  | \t\t  ^^^^^^^\n");
    // The end of a file, and the bracket that was never closed
    check(&t, "function main()\n    var a = [\n        1,\n        2\n",
          "p.nw:4:10: error: expected ']'\n  |\n4 |         2\n  |          ^\np.nw:2:13: note: this '[' is not closed\n");
    check(&t, "function main()\n    var a = max(\n        1,\n        2\n    ;\nend\n",
          "p.nw:2:16: note: this '(' is not closed\n");
    // Inside other expressions
    check(&t, "function main()\n    var n = String(Int(String(\n        3 * (4 + nothing))));\nend\n",
          "p.nw:3:18: error: 'nothing' is not declared\n");
    // A line too long for columns: the right line, without a column, never
    // another line
    let long = "a".repeat(1_000_100);
    check(&t, &format!("function main()\n    var y = 1;\n    var x = \"{long}\"; var z = nothing;\nend\n"),
          "p.nw:3:5: error: 'nothing' is not declared\n");
    // Too many lines, or files, for the numbers of places
    check(&t, &format!("function main()\n{}end\n", "\n".repeat(1_000_000)),
          "p.nw:1:1: error: a file may have at most 999999 lines\n");
    let mut many = String::new();
    for i in 0..4000 {
        many.push_str(&format!("import many.m{i};\n"));
        t.write(&format!("many/m{i}.nw"), &format!("function f{i}()\nend\n"));
    }
    check(&t, &format!("{many}function main()\nend\n"), "error: a program may have at most 4000 source files\n");
    check(&t, "function main()\n    var s = \"\"\"\n    open\n", "error: unterminated multi-line string");
    check(&t, "function main()\nend\n/* open\n", "error: unterminated block comment");
    // A macro of the program: its own text is reported at the call, with its
    // name; an argument where it is written
    let shown = "import Nawa.IO;\nmacro show!(v as Expr)\n    var t = v + 1;\n    echo!(t);\nend\n";
    check(&t, &format!("{shown}function main()\n    show!(\"a\");\nend\n"), "(in the copy of macro 'show!')");
    check(&t, &format!("{shown}function main()\n    show!(2\n        + nothing);\nend\n"),
          "p.nw:8:11: error: 'nothing' is not declared\n");
    // A generic function: where the generic is written
    check(&t, "function twice of T(x as T) as T\n    return x\n        + missing;\nend\n\
               function main()\n    var a = twice(1);\nend\n",
          "p.nw:3:11: error:");
    // Ownership and borrowing
    check(&t, "import Nawa.Types.*;\nfunction main()\n    var a = owned Buffer of Int32(4);\n    var b = move a;\n    \
               var n = 1\n        + a.length;\nend\n",
          "p.nw:6:11: error: 'a' was moved and cannot be used\n");
    check(&t, "import Nawa.Types.*;\nfunction main()\n    var a = owned Buffer of Int32(4);\n    var b = move a;\n    \
               var n = a.length;\nend\n", "p.nw:4:13: note: 'a' is moved here\n");
    check(&t, "import Nawa.Types.*;\nfunction main()\n    var a = owned Buffer of Int32(4);\n    \
               borrow mut a as view\n        var other = borrow a;\n    end\nend\n",
          "p.nw:5:");

    // A mistake in an imported file names that file
    t.write("lib/util.nw", "function half(n as Int) as Int\n    return n\n        + absent;\nend\n");
    check(&t, "import lib.util;\nfunction main()\n    var x = half(2);\nend\n",
          "util.nw:3:11: error: 'absent' is not declared");

    // At run time: the line of the operator, call or index that failed, on the
    // VM and built; built without the source there is no excerpt
    t.write("lib/div.nw", "function div(a as Int, b as Int) as Int\n    return a\n        / b;\nend\n");
    let failures = [
        ("import lib.div;\nfunction main()\n    var x =\n        div(1,\n            0);\nend\n",
         ("div.nw:3:", "division by zero"), "at main (p.nw:4)"),
        ("function main()\n    var list = [1, 2];\n    var i = 5;\n    var x = 1\n        + list[i];\nend\n",
         ("p.nw:5:", "error:"), ""),
        ("function main()\n    var big = 9223372036854775807;\n    var x = big\n        - 1\n        + big;\nend\n",
         ("p.nw:5:", "error:"), ""),
    ];
    for (source, first, also) in failures {
        let said = t.refused(source);
        let head = said.lines().next().unwrap();
        assert!(head.contains(first.0) && head.contains(first.1) && said.contains(also), "{source}\n{said}");
        for flags in [&[][..], &["--no-source"][..]] {
            let mut words = vec!["build", "p.nw", "-o", "p.exe"];
            words.extend(flags);
            let made = t.nawa(&words);
            assert!(made.status.success(), "{}", text(&made.stderr));
            let run = Command::new(t.scratch.join("p.exe")).output().unwrap();
            let built_said = text(&run.stderr);
            let head = built_said.lines().next().unwrap();
            assert!(head.contains(first.0) && head.contains(first.1), "{source}\n{built_said}");
            assert_eq!(built_said.contains(" | "), flags.is_empty(), "{built_said}");
        }
    }
    let _ = std::fs::remove_dir_all(&t.scratch);
}

// Token ranges in bytes and UTF-16 columns, and that the lexer keeps every
// character (selfhost/positions.nw)
#[test]
fn tokens_cover_the_text_as_it_is_on_disk() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let file = std::env::temp_dir().join(format!("nawa-positions-{}.nw", std::process::id()));
    let source = "\u{feff}var اسم = \"مرحبا 😀 e\u{301}\"; // تعليق\r\n\r\n\t/* a\r\nb */ x = \"\"\"\r\n  one  \r\n  \"\"\";\r\nz";
    std::fs::write(&file, source).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_nawa"))
        .args(["--legacy-front", "selfhost/positions.nw"]).arg(&file)
        .current_dir(root).output().unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let out = text(&out.stdout);
    let mut tokens = Vec::new();
    let mut covered = 0;
    for line in out.lines() {
        let words: Vec<&str> = line.split(' ').collect();
        if words[0] == "piece" {
            let (from, to): (usize, usize) = (words[2].parse().unwrap(), words[3].parse().unwrap());
            assert_eq!(from, covered, "{out}");
            covered = to;
        } else {
            let number = |at: usize| words[at].parse::<usize>().unwrap();
            tokens.push((number(1), number(2), number(3), &source[number(4)..number(5)]));
        }
    }
    // The pieces are the whole text, with nothing left out or twice
    assert_eq!(covered, source.len(), "{out}");
    assert_eq!(tokens, [
        (1, 1, 1, "var"), (1, 5, 5, "اسم"), (1, 9, 9, "="), (1, 11, 11, "\"مرحبا 😀 e\u{301}\""),
        // The emoji is one column and two UTF-16 units
        (1, 23, 24, ";"),
        (4, 6, 6, "x"), (4, 8, 8, "="), (4, 10, 10, "\"\"\"\r\n  one  \r\n  \"\"\""), (6, 6, 6, ";"),
        (7, 1, 1, "z"), (7, 2, 2, ""),
    ], "{out}");
}
