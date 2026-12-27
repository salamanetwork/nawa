// selfhost/ holds the parts of Nawa written in Nawa. The lexer there has to
// read every program, right or wrong, exactly as src/lexer.rs does
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

// Texts that try the corners, and the mistakes the lexer reports
const CASES: &[&str] = &[
    "\"abc", "\"ab\n\"", "/* open", "/* a */ x /*/", "0x", "0b2", "0xFG", "0x_1", "1_", "1__2",
    "1_000.5_0", "99999999999999999999", "0xFFFFFFFFFFFFFFFF", "0x7FFFFFFFFFFFFFFF",
    "0x8000000000000000", "9223372036854775807", "9223372036854775808",
    "11111111111111111111111111111111111111111111111111d",
    "100000000000000000000.0", "0.1 2.50 1.0 1e5 5d 5.5d 5dx 5_d", "1..3 1..<3 1.x",
    "''", "'ab'", "'", "'\\q'", "'\\u{41}'", "'\\u{}'", "'\\u{D800}'", "'\\u{110000}'",
    "'\\u{1234567}'", "'\\u41'", "\"\\u{1F600}\\e\\0\\n\\t\"", "\"\\q\"",
    "\"a${b}c\"", "\"a${\"x}y\"}c\"", "\"${ {1} }\"", "\"${\"${x}\"}\"", "\"${x\"",
    "\"${'}'}\"", "\"${\\\"q\\\"}\"", "\"$ {x}\"", "\"${a\n}\"", "\"${\"\"\"}\"",
    "\"\"\"\n  a\n    b\n  \"\"\"", "\"\"\"\r\n  a\r\n\r\n  b\\n\r\n  \"\"\"", "\"\"\"x\n\"\"\"",
    "\"\"\"\n  a\n b\n   \"\"\"", "\"\"\"\n  \\q\n  \"\"\"", "\"\"\"\n  a\\\n  \"\"\"",
    "\"\"\"\n abc", "r\"a\\b${x}\"", "r\"abc", "r\"\"\"\n  a\\q ${y}\n  \"\"\"",
    "\u{feff}var x", "a!=b x! echo!\"hi\" y!==1", "h\u{e9}llo _x x1 \u{663} x\u{663}", "@",
    "a # b", "`", "$", "\\",
    "<<= >>= **= ** *= |> | || ?? ?. ? => = == != <= >= ~ ^= &= & { }",
    "a\u{a0}b\u{2003}c\u{c}d", "\"a\tb\u{1}c\"", "'\\''", "'\"'",
    "self result test match step spawn", "////x\n//\ny",
];

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace("\r\n", "\n")
}

fn output(program: &Path, args: &[&Path]) -> String {
    let ran = Command::new(program).args(args).output().unwrap();
    assert_eq!(text(&ran.stderr), "", "{args:?}");
    text(&ran.stdout)
}

fn programs(at: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(at).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            programs(&path, found);
        } else if path.extension().map_or(false, |e| e == "nw") {
            found.push(path);
        }
    }
}

#[test]
fn the_lexer_written_in_nawa_reads_as_the_rust_one() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let scratch = std::env::temp_dir().join(format!("nawa-selfhost-{}", std::process::id()));
    fs::create_dir_all(&scratch).unwrap();
    let mut files = Vec::new();
    for folder in ["examples", "lib", "tests", "bench", "selfhost"] {
        programs(&root.join(folder), &mut files);
    }
    for (number, case) in CASES.iter().enumerate() {
        let path = scratch.join(format!("case{number}.nw"));
        fs::write(&path, case).unwrap();
        files.push(path);
    }

    let nawa = Path::new(env!("CARGO_BIN_EXE_nawa"));
    let lexer = root.join("selfhost/lex.nw");
    // The same lexer, built, when clang is there
    let built = scratch.join(if cfg!(windows) { "lex.exe" } else { "lex" });
    let made = Command::new(nawa).arg("build").arg(&lexer).arg("-o").arg(&built).output().unwrap();
    let said = text(&made.stderr);
    let has_clang = !said.contains("cannot run 'clang'")
        || std::env::var_os("NAWA_REQUIRE_CLANG").is_some();
    if has_clang {
        assert!(made.status.success(), "{said}");
    }

    for file in &files {
        let wanted = output(nawa, &[Path::new("tokens"), file]);
        assert_eq!(output(nawa, &[&lexer, file]), wanted, "{}", file.display());
        if has_clang {
            assert_eq!(output(&built, &[file]), wanted, "built: {}", file.display());
        }
    }
    let _ = fs::remove_dir_all(scratch);
}

// The parser in Nawa builds the same tree as src/parser.rs, or reports the
// same mistake at the same place: for expressions, pieces of code, small files
// with every kind of declaration, and every .nw file of the project
#[test]
fn the_parser_written_in_nawa_builds_the_same_trees() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let nawa = Path::new(env!("CARGO_BIN_EXE_nawa"));
    let parser = root.join("selfhost/parse.nw");

    // The parser built, when clang is there
    let scratch = std::env::temp_dir().join(format!("nawa-parser-{}", std::process::id()));
    fs::create_dir_all(&scratch).unwrap();
    let built = scratch.join(if cfg!(windows) { "parse.exe" } else { "parse" });
    let made = Command::new(nawa).arg("build").arg(&parser).arg("-o").arg(&built).output().unwrap();
    let said = text(&made.stderr);
    let clang = !said.contains("cannot run 'clang'")
        || std::env::var_os("NAWA_REQUIRE_CLANG").is_some();
    if clang {
        assert!(made.status.success(), "{said}");
    }

    // All the .nw files as one input, with "---" between them
    let mut all = Vec::new();
    for folder in ["examples", "lib", "tests", "bench", "selfhost"] {
        nawa_files(&root.join(folder), &mut all);
    }
    all.sort();
    assert!(all.len() > 50, "{}", all.len());
    let everything = scratch.join("everything.txt");
    let sources: Vec<String> = all.iter()
        .map(|f| fs::read_to_string(f).unwrap().replace('\r', "").trim_start_matches('\u{feff}').into())
        .collect();
    fs::write(&everything, sources.join("\n---\n")).unwrap();

    let kinds = [
        ("expressions", root.join("tests/expressions.txt")),
        ("statements", root.join("tests/statements.txt")),
        ("tree", root.join("tests/declarations.txt")),
        ("tree", everything.clone()),
    ];
    for (kind, cases) in kinds {
        let wanted = output(nawa, &[Path::new(kind), &cases]);
        // What each line of the output is about: a line of the file, or a
        // piece between "---"
        let written = fs::read_to_string(&cases).unwrap().replace('\r', "");
        let about: Vec<&str> = match kind {
            "expressions" => written.lines().filter(|l| !l.trim().is_empty()).collect(),
            _ => written.split("\n---\n").collect(),
        };
        // A tree takes a line for each declaration, with "---" between files;
        // the other two write one line for each case
        let parts = |output: &str| -> Vec<String> {
            match kind {
                "tree" => output.split("---\n").map(|p| p.replace('\r', "")).collect(),
                _ => output.lines().map(String::from).collect(),
            }
        };
        let wanted = parts(&wanted);
        assert_eq!(wanted.len(), about.len(), "{kind}");
        let same = |found: String, how: &str| {
            let found = parts(&found);
            for ((case, wanted), found) in about.iter().zip(&wanted).zip(&found) {
                assert_eq!(found, wanted, "{how}: {case}");
            }
            assert_eq!(found.len(), about.len(), "{how}");
        };
        let mut args = vec![parser.as_path()];
        if kind != "expressions" {
            args.push(Path::new(kind));
        }
        args.push(&cases);
        same(output(nawa, &args), "run");
        if clang {
            same(output(&built, &args[1..]), "built");
        }
    }
    let _ = fs::remove_dir_all(scratch);
}

// Every .nw file under a folder
fn nawa_files(folder: &Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            nawa_files(&path, found);
        } else if path.extension().map_or(false, |e| e == "nw") {
            found.push(path);
        }
    }
}
