// The front end in Nawa, which "nawa" uses when it is there, must behave as the
// legacy one in Rust does: the same output, reports and exit code, for running,
// for "test", in the REPL and in built programs. It is built here as a
// distribution builds it, which needs clang.
mod common;

use common::what_is_said;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn nawa_files(folder: &Path) -> Vec<String> {
    let mut files: Vec<String> = std::fs::read_dir(folder).unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "nw"))
        .map(|path| path.to_str().unwrap().replace('\\', "/"))
        .collect();
    files.sort();
    files
}

#[test]
fn the_new_front_behaves_as_nawa_does() {
    let nawa = env!("CARGO_BIN_EXE_nawa");
    let clang = std::env::var("NAWA_CLANG").unwrap_or_else(|_| "clang".into());
    if Command::new(clang).arg("--version").output().is_err() {
        assert!(std::env::var_os("NAWA_REQUIRE_CLANG").is_none(), "clang is needed");
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let scratch = std::env::temp_dir().join(format!("nawa-newfront-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    let front: PathBuf = scratch.join(format!("nawa-front{}", std::env::consts::EXE_SUFFIX));
    let built = Command::new(nawa).args(["--legacy-front", "build", "selfhost/module.nw", "-o"]).arg(&front)
        .current_dir(root).output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));

    let run = |at: &Path, words: &[&str], typed: &str| {
        let mut child = Command::new(nawa)
            .args(words)
            .current_dir(at)
            .env("NAWA_FRONT", &front)
            .env("NAWA_LIBRARY", root.join("lib/Nawa"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let _ = child.stdin.take().unwrap().write_all(typed.as_bytes());
        let out = child.wait_with_output().unwrap();
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).replace('\r', "");
        (out.status.code(), text(&out.stdout), text(&out.stderr))
    };
    let same = |at: &Path, words: &[&str], typed: &str| {
        let mut legacy = vec!["--legacy-front"];
        legacy.extend(words);
        // With NAWA_FRONT set, plain "nawa" is the front end in Nawa
        let (new, old) = (run(at, words, typed), run(at, &legacy, typed));
        assert_eq!((new.0, new.1, what_is_said(&new.2)), (old.0, old.1, what_is_said(&old.2)), "{words:?}");
    };

    // What only this front end has: run on the VM and built, and refused
    for name in ["depth", "grid", "packed", "widths", "each", "bindings", "variadic", "reference", "semicolons", "extends", "matrix", "reshape", "owned", "ownedpaths", "borrow", "flow", "macroowned", "lambdas", "methodrefs", "throwing", "numbers", "math", "floattext", "clauses", "generics", "safeaccess", "moduleonly", "operators", "extendvalues", "equality", "floatkeys", "extendtypes", "genericmethods", "constraints", "accessors", "constructors", "superctor", "imports", "reexports", "genericnames", "extensions", "views", "mapget", "initorder", "genericvalues", "compound"] {
        let source = format!("tests/newfront/{name}.nw");
        let wanted = std::fs::read_to_string(root.join(format!("tests/newfront/{name}.expected"))).unwrap().replace('\r', "");
        let (code, out, err) = run(root, &[&source], "");
        assert_eq!((code, out), (Some(0), wanted.clone()), "{err}");
        let program = scratch.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
        let (code, _, err) = run(root, &["build", &source, "-o", program.to_str().unwrap()], "");
        assert_eq!(code, Some(0), "{err}");
        let built_out = Command::new(&program).output().unwrap();
        let said = String::from_utf8_lossy(&built_out.stderr).into_owned();
        assert_eq!(built_out.status.code(), Some(0), "{name}: {said}");
        assert_eq!(said, "", "{name}");
        assert_eq!(String::from_utf8_lossy(&built_out.stdout).replace('\r', ""), wanted, "{name}");
        // The ownership programs again with every handle and borrow checked:
        // they say the same, and report nothing
        if ["owned", "ownedpaths", "borrow", "flow", "macroowned"].contains(&name) {
            let on_vm = Command::new(nawa).arg(&source).current_dir(root)
                .env("NAWA_FRONT", &front).env("NAWA_LIBRARY", root.join("lib/Nawa"))
                .env("NAWA_CHECK_MEMORY", "1").output().unwrap();
            let checked = scratch.join(format!("{name}-checked{}", std::env::consts::EXE_SUFFIX));
            let (code, _, err) = run(root, &["build", &source, "--check-memory", "-o", checked.to_str().unwrap()], "");
            assert_eq!(code, Some(0), "{err}");
            for out in [on_vm, Command::new(&checked).output().unwrap()] {
                let said = String::from_utf8_lossy(&out.stdout).replace('\r', "");
                assert_eq!((said, String::from_utf8_lossy(&out.stderr).into_owned()), (wanted.clone(), String::new()), "{name}");
            }
        }
    }
    // A failed test or REPL input gives back its buffers, also moved ones
    let (code, out, _) = run(root, &["test", "tests/newfront/ownedfail.nw"], "");
    assert!(code == Some(1) && out.contains("ok    nothing is left") && out.ends_with("1 passed, 4 failed\n"), "{out}");
    let typed = "function divide(d as Int) as Int\n    var b = owned Buffer of Int(1000);\n    return 1 / d;\nend\n\
        function eat(take x as OwnedBuffer of Int, d as Int)\n    var y = 1 / d;\nend\n\
        function pass()\n    var b = owned Buffer of Int(5);\n    eat(move b, 0);\nend\n\
        divide(0)\npass()\ndivide(0)\npass()\nMemory.owned()\n";
    let (_, out, _) = run(&scratch, &[], typed);
    assert!(out.ends_with("> 0\n> \n") && out.matches("division by zero").count() == 4, "{out}");
    // Warnings are shown only when asked for, and do not stop the program
    let warned = "tests/newfront/warnings.nw";
    let (code, out, err) = run(root, &[warned], "");
    assert_eq!((code, out.as_str(), err.as_str()), (Some(0), "13\n0\n1\n", ""));
    let (code, _, err) = run(root, &["--warnings", warned], "");
    assert_eq!((code, err.matches("warning: [NW001]").count(), err.matches("warning: [NW002]").count()),
               (Some(0), 4, 1), "{err}");
    let (code, out, err) = run(root, &["--warnings-as-errors", warned], "");
    assert!(code != Some(0) && out.is_empty() && err.contains("warnings are errors here"), "{err}");
    for case in include_str!("newfront/mistakes.txt").replace("\r\n", "\n").split("---\n") {
        let said = case.lines().next().unwrap().trim_start_matches("// ");
        std::fs::write(scratch.join("wrong.nw"), case).unwrap();
        let (code, _, err) = run(&scratch, &["wrong.nw"], "");
        assert!(code != Some(0) && err.contains(said), "{case}\n{err}");
    }

    // Selective imports hide the rest, and "public import" passes on
    std::fs::create_dir_all(scratch.join("impshop")).unwrap();
    for file in ["Order", "Facade", "LoopA", "LoopB"] {
        let text = std::fs::read_to_string(root.join(format!("tests/newfront/impshop/{file}.nw"))).unwrap();
        std::fs::write(scratch.join(format!("impshop/{file}.nw")), text).unwrap();
    }
    for (imports, line, said) in [
        ("import sqrt from Nawa.Math;", "echo! Math.abs(-1);", "'Math' is not imported: add it to the import from 'Nawa.Math'"),
        ("import impshop.Facade;", "echo! Math.abs(-1);", "'Math' is not imported: add 'import Nawa.Math;'"),
        ("import secret from impshop.Facade;", "", "module 'impshop.Facade' has no 'secret'"),
        ("import x from impshop.LoopA;", "", "'public import' of 'x' goes in a circle"),
        ("public import Nawa.Math;", "", "'public import' names single things"),
        ("import impshop.Facade as facade;", "echo! facade.sqrt(1.0);", "'sqrt' cannot be reached through 'facade'"),
    ] {
        let text = format!("import Nawa.IO;\n{imports}\nfunction main()\n{line}\nend\n");
        std::fs::write(scratch.join("wrong.nw"), text).unwrap();
        let (code, _, err) = run(&scratch, &["wrong.nw"], "");
        assert!(code != Some(0) && err.contains(said), "{imports} {line}\n{err}");
    }

    // A construction that goes wrong stops the program, and a field that was
    // never given a value is never read as one
    for (case, said) in [
        ("class C invariant self.n >= 0 public var n as Int = 0; function C(n as Int) self.n = n; end function C() self(-1); end end end\nfunction main() var c = new C(); end\n", "'invariant' failed in 'C'"),
        ("open class P invariant self.n >= 0 public var n as Int = 0; function P(n as Int) self.n = n; end end end\nclass C inherits P public function C() super(-1); end end end\nfunction main() var c = new C(); end\n", "'invariant' failed"),
        ("import Nawa.IO;\nclass C public property n as Int; function C(a as Int) echo! self.n; self.n = a; end end end\nfunction main() var c = new C(1); end\n", "field has no value yet"),
    ] {
        std::fs::write(scratch.join("wrong.nw"), case).unwrap();
        let (code, _, err) = run(&scratch, &["wrong.nw"], "");
        assert!(code != Some(0) && err.contains(said), "{case}\n{err}");
    }

    // More classes than one declaration may copy by itself: inferring still works
    let mut many = String::from("import Nawa.IO;\nclass Box of T public property v as T; function Box(v as T) self.v = v; end end end\n");
    for i in 0..220 {
        many.push_str(&format!("class C{i} end\n"));
    }
    many.push_str("function one() as Int return 1; end\nfunction main()\n");
    for i in 0..220 {
        many.push_str(&format!("var b{i} = new Box(new C{i}());\n"));
    }
    many.push_str("var t = spawn one();\necho! t.wait();\nend\n");
    std::fs::write(scratch.join("many.nw"), many).unwrap();
    let (code, out, err) = run(&scratch, &["many.nw"], "");
    assert_eq!((code, out.as_str()), (Some(0), "1\n"), "{err}");

    // "public import" passes names, never "extend": those are seen by the
    // files that import the declaring file itself
    std::fs::write(scratch.join("pass_low.nw"), "function one() as Int return 1; end\nextend Int\n    function low() as Int return self; end\nend\n").unwrap();
    std::fs::write(scratch.join("pass_mid.nw"), "public import one from pass_low;\nextend Int\n    function mid() as Int return self; end\nend\n").unwrap();
    for (line, said) in [("echo! one().mid();", ""), ("echo! one().low();", "low")] {
        let text = format!("import Nawa.IO;\nimport one from pass_mid;\nfunction main()\n{line}\nend\n");
        std::fs::write(scratch.join("wrong.nw"), text).unwrap();
        let (code, out, err) = run(&scratch, &["wrong.nw"], "");
        if said.is_empty() {
            assert_eq!((code, out.as_str()), (Some(0), "1\n"), "{err}");
        } else {
            assert!(code != Some(0) && err.contains(said), "{line}\n{err}");
        }
    }

    // What one file takes from a standard module does not depend on what the
    // other files import, or on the order they are read in
    for (name, text) in [
        ("vis_whole", "import Nawa.Math;\nfunction whole() as Float return Math.abs(-1.5); end\n"),
        ("vis_bad", "import sqrt from Nawa.Math;\nfunction bad() as Float return Math.abs(-1.5); end\n"),
        ("vis_good", "import sqrt from Nawa.Math;\nfunction good() as Float return sqrt(4.0); end\n"),
    ] {
        std::fs::write(scratch.join(format!("{name}.nw")), text).unwrap();
    }
    let hidden = "'Math' is not imported: add it to the import from 'Nawa.Math'";
    for (imports, line, said) in [
        ("import vis_whole;\nimport vis_bad;", "echo! whole();", hidden),
        ("import vis_bad;\nimport vis_whole;", "echo! whole();", hidden),
        ("import vis_whole;\nimport sqrt from Nawa.Math;", "echo! Math.abs(-1);", hidden),
        ("import sqrt as root from Nawa.Math;\nimport vis_whole;", "echo! sqrt(1.0);", "unknown function 'sqrt'"),
        ("import sqrt as f from Nawa.Math;\nimport abs as f from Nawa.Math;", "", "'f' is imported twice"),
        ("import vis_good;\nimport Nawa.Math;", "echo! good(); echo! Math.abs(-2);", ""),
    ] {
        let text = format!("import Nawa.IO;\n{imports}\nfunction main()\n{line}\nend\n");
        std::fs::write(scratch.join("wrong.nw"), text).unwrap();
        let (code, out, err) = run(&scratch, &["wrong.nw"], "");
        if said.is_empty() {
            assert_eq!((code, out.as_str()), (Some(0), "2.0\n2\n"), "{imports}\n{err}");
        } else {
            assert!(code != Some(0) && err.contains(said), "{imports} {line}\n{err}");
        }
    }

    // In the REPL a name given with "as" stays, until it is given to something
    // else or declared; a refused input leaves none
    let typed = "import sqrt as root from Nawa.Math;\nimport nothing as gone from impshop.Order;\n\
        root(16.0)\ngone\nimport abs as root from Nawa.Math;\nroot(-3)\nvar root = 7\nroot\n:reset\nroot\n";
    let (_, said, _) = run(&scratch, &["repl"], typed);
    for wanted in ["> 4.0\n", "module 'impshop.Order' has no 'nothing'", "'gone' is not declared", "> 3\n", "> 7\n",
                   "'root' is not declared"] {
        assert!(said.contains(wanted), "{wanted}\n{said}");
    }

    // Generic and static extensions and extension methods as values are seen
    // like every "extend": where the declaring file is imported
    std::fs::write(scratch.join("more_low.nw"), "class Crate of T public property v as T; function Crate(v as T) self.v = v; end end end\n").unwrap();
    std::fs::write(scratch.join("more_ext.nw"), "import more_low;\nextend Crate of T\n    function get() as T return self.v; end\n    static function one() as Int return 1; end\nend\nextend Int\n    function inc() as Int return self + 1; end\nend\n").unwrap();
    std::fs::write(scratch.join("more_mid.nw"), "import more_ext;\nfunction mid() as Int return 0; end\n").unwrap();
    for (line, said) in [
        ("echo! new Crate(5).get();", "'get' is added by 'extend' in module 'more_ext'"),
        ("echo! Crate.one();", "'one' is added by 'extend' in module 'more_ext'"),
        ("var f = 1.inc;", "'inc' is added by 'extend' in module 'more_ext'"),
        ("echo! mid();", ""),
    ] {
        let text = format!("import Nawa.IO;\nimport more_low;\nimport more_mid;\nfunction main()\n{line}\nend\n");
        std::fs::write(scratch.join("wrong.nw"), text).unwrap();
        let (code, _, err) = run(&scratch, &["wrong.nw"], "");
        assert!(if said.is_empty() { code == Some(0) } else { code != Some(0) && err.contains(said) }, "{line}\n{err}");
        let direct = format!("import Nawa.IO;\nimport more_low;\nimport more_ext;\nfunction main()\necho! new Crate(5).get(); echo! Crate.one(); var f = 1.inc; echo! f();\nend\n");
        std::fs::write(scratch.join("wrong.nw"), direct).unwrap();
        let (code, out, err) = run(&scratch, &["wrong.nw"], "");
        assert_eq!((code, out.as_str()), (Some(0), "5\n1\n2\n"), "{err}");
    }

    // "module function" seen from another file
    let maker = include_str!("newfront/moduleonly_maker.nw");
    std::fs::write(scratch.join("moduleonly_maker.nw"), maker).unwrap();
    for (line, said) in [
        ("echo! Match.raw(\"x\").text;", "'Match.raw' is for the module"),
        ("var f = Match.raw;\necho! f(\"x\").text;", "'Match.raw' is for the module"),
        ("echo! new Box of Int(1).item;", "the constructor of 'Box of Int' is for the module"),
        ("class C inherits Match public function C() as Self super(\"x\", null); end end end\necho! 1;",
         "the constructor of 'Match' is for the module"),
    ] {
        let text = format!("import Nawa.IO;\nimport moduleonly_maker;\n{line}\n");
        std::fs::write(scratch.join("wrong.nw"), text).unwrap();
        let (code, _, err) = run(&scratch, &["wrong.nw"], "");
        assert!(code != Some(0) && err.contains(said), "{line}\n{err}");
    }

    // "extend" is seen in its own file and in the files that import it, not
    // through them
    std::fs::write(scratch.join("ext_tools.nw"), "extend Int\n    function twice() as Int\n        return self * 2;\n    end\nend\n").unwrap();
    std::fs::write(scratch.join("ext_mid.nw"), "import ext_tools;\nfunction four() as Int return 2.twice(); end\n").unwrap();
    std::fs::write(scratch.join("wrong.nw"), "import Nawa.IO;\nimport ext_mid;\nimport ext_tools;\necho! four().twice();\n").unwrap();
    let (code, out, err) = run(&scratch, &["wrong.nw"], "");
    assert_eq!((code, out.as_str()), (Some(0), "8\n"), "{err}");
    std::fs::write(scratch.join("wrong.nw"), "import Nawa.IO;\nimport ext_mid;\necho! four().twice();\n").unwrap();
    let (code, _, err) = run(&scratch, &["wrong.nw"], "");
    assert!(code != Some(0) && err.contains("'twice' is added by 'extend' in module 'ext_tools'"), "{err}");

    // Programs that run, fail while running, and have "test" blocks
    for folder in ["tests/modules", "tests/baseline", "examples"] {
        for file in nawa_files(&root.join(folder)) {
            let text = std::fs::read_to_string(&file).unwrap();
            // Programs that read the clock or chance cannot be compared
            if text.contains("Time.") || text.contains("Random.") {
                continue;
            }
            let file = file[root.to_str().unwrap().len() + 1..].to_string();
            same(root, &[&file], "");
            if text.contains("test \"") {
                same(root, &["test", &file], "");
            }
        }
    }

    // Every mistake is reported in the same words, with the same exit code
    let mistakes = include_str!("mistakes.txt").replace("\r\n", "\n");
    let mut wrong: Vec<&str> = mistakes.split("\n---\n").collect();
    wrong.push("function main() as Void\n    var x = (1 + ;\nend\n");
    for text in wrong {
        std::fs::write(scratch.join("wrong.nw"), text).unwrap();
        same(&scratch, &["wrong.nw"], "");
    }
    same(&scratch, &["missing.nw"], "");

    // Arguments and the input are the program's
    let echo = "import Nawa.IO;\nfunction main(args as Array of String) as Void\n    \
                echo! Console.readLine() ?? \"-\";\n    echo! args;\nend\n";
    std::fs::write(scratch.join("echo.nw"), echo).unwrap();
    same(&scratch, &["echo.nw", "one", "--test", "two words"], "typed\n");

    // Built programs: "nawa build" goes through the front end in Nawa too
    for (number, file) in ["tests/modules/values.nw", "examples/everything.nw"].iter().enumerate() {
        if !root.join(file).is_file() {
            continue;
        }
        let built = |name: &str, front: &[&str]| {
            let program = scratch.join(format!("{name}{number}{}", std::env::consts::EXE_SUFFIX));
            let mut words: Vec<&str> = front.to_vec();
            words.extend(["build", file, "-o", program.to_str().unwrap()]);
            let (code, _, errors) = run(root, &words, "");
            assert_eq!(code, Some(0), "{file}: {errors}");
            let out = Command::new(&program).current_dir(&scratch).stdin(Stdio::null())
                .output().unwrap();
            (out.status.code(), out.stdout, out.stderr)
        };
        assert_eq!(built("new", &[]), built("old", &["--legacy-front"]), "{file}");
    }

    // The REPL: the same sessions, the same words (docs/ar/REPL-DESIGN.md)
    let sessions = scratch.join("sessions");
    std::fs::create_dir_all(sessions.join("m")).unwrap();
    std::fs::write(sessions.join("m/util.nw"), UTIL).unwrap();
    for file in ["values", "types", "errors", "tasks", "literals"] {
        let typed = std::fs::read_to_string(root.join(format!("tests/repl/{file}.txt"))).unwrap();
        let typed = typed.replace('\r', "");
        let wanted = run(&sessions, &["--legacy-front", "repl"], &typed);
        // The REPL writes its reports with the rest of what it says
        let new = run(&sessions, &["repl"], &typed);
        assert_eq!((new.0, what_is_said(&new.1), new.2), (wanted.0, what_is_said(&wanted.1), wanted.2), "{file}");
    }

    // Running is never repeated, however much is compiled again
    let mut typed = String::from("File.append(\"log.txt\", \"once\\n\")\n");
    for number in 0..30 {
        typed.push_str(&format!("var a{number} = {number}\n"));
    }
    typed.push_str("a29\n");
    let (_, out, _) = run(&sessions, &[], &typed);
    assert!(out.ends_with("29\n> \n"), "{out}");
    assert_eq!(std::fs::read_to_string(sessions.join("log.txt")).unwrap(), "once\n");

    // An imported file stays as it was first read, until ":reset"
    let typed = "import m.util;\nvar f = function() => version()\n\
        File.write(\"m/util.nw\", \"function version() as String return \\\"new\\\"; end\")\n\
        f()\nversion()\n:reset\nimport m.util;\nversion()\n";
    let (_, out, _) = run(&sessions, &[], typed);
    assert!(out.ends_with("true\n> old\n> old\n> > > new\n> \n"), "{out}");

    // "Env.exit" ends "nawa" with its code
    assert_eq!(run(&sessions, &[], "Env.exit(3)\n").0, Some(3));
    let _ = std::fs::remove_dir_all(&scratch);
}

const UTIL: &str = "function twice(x as Int) as Int\n    return x * 2;\nend\n\
    function boom() as Int\n    return 1 / 0;\nend\n\
    function version() as String\n    return \"old\";\nend\n";

// "nawa" never turns to the front end in Rust by itself
// Only the presentation may differ: what is said, where, and everything that
// is not part of a report must still be compared
#[test]
fn the_comparison_keeps_every_real_difference() {
    let report = "p.nw:2:5: error: 'x' is not declared\n  |\n2 |     x;\n  |     ^\np.nw:1:1: note: here\n  |\n";
    let other = "p.nw:2:9: error: 'x' is not declared\n  |\n2 |     x;\n  |         ~\n";
    assert_eq!(what_is_said(report), what_is_said(other));
    for different in [
        "p.nw:3:5: error: 'x' is not declared\n",        // another line
        "q.nw:2:5: error: 'x' is not declared\n",        // another file
        "p.nw:2:5: error: 'y' is not declared\n",        // another message
        "p.nw:2:5: warning: 'x' is not declared\n",      // another kind
        "p.nw:2:5: error: 'x' is not declared\nmore\n",  // something more
        "",                                              // success
    ] {
        assert_ne!(what_is_said(report), what_is_said(different), "{different}");
    }
    assert_ne!(what_is_said("| a\n"), what_is_said("| b\n"));
}

#[test]
fn a_missing_front_end_is_said_and_not_replaced() {
    let nawa = Path::new(env!("CARGO_BIN_EXE_nawa"));
    let beside = nawa.with_file_name(format!("nawa-front{}", std::env::consts::EXE_SUFFIX));
    if beside.is_file() {
        return;
    }
    let out = Command::new(nawa).arg("examples/demo.nw")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .env_remove("NAWA_LEGACY_FRONT")
        .env_remove("NAWA_FRONT")
        .stdin(Stdio::null())
        .output().unwrap();
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success() && out.stdout.is_empty(), "{said}");
    assert!(said.contains("the front end is not at") && said.contains("--legacy-front"), "{said}");
}
