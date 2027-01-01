// "private" in the modules of the standard library ("import Nawa.X"), which are
// read by another path than a program's own files. The library used here is a
// copy in which two modules are replaced by the stand-ins of tests/official, so
// no module has to be added to the real one. Needs clang (NAWA_REQUIRE_CLANG
// makes its absence a failure).
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace('\r', "")
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

// "nawa" with the front end in Nawa and the given library
fn nawa(front: &Path, library: &Path, here: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_nawa"));
    command.env("NAWA_FRONT", front).env("NAWA_LIBRARY", library).current_dir(here);
    command
}

fn run(mut command: Command, words: &[&str]) -> Output {
    command.args(words).output().unwrap()
}

#[test]
fn a_library_module_keeps_its_private_names() {
    let clang = std::env::var("NAWA_CLANG").unwrap_or_else(|_| "clang".into());
    if Command::new(clang).arg("--version").output().is_err() {
        assert!(std::env::var_os("NAWA_REQUIRE_CLANG").is_none(), "clang is required but is not there");
        eprintln!("skipped: no clang");
        return;
    }
    let folder = std::env::temp_dir().join(format!("nawa-official-{}", std::process::id()));
    let library = folder.join("library");
    std::fs::create_dir_all(&library).unwrap();
    for entry in std::fs::read_dir(root().join("lib/Nawa")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().map_or(false, |e| e == "nw") {
            std::fs::copy(&path, library.join(path.file_name().unwrap())).unwrap();
        }
    }
    let here = root().join("tests/official");
    for name in ["Event.nw", "Path.nw"] {
        std::fs::copy(here.join(name), library.join(name)).unwrap();
    }

    // The front end is built with the real library
    let front = folder.join(if cfg!(windows) { "front.exe" } else { "front" });
    let built = Command::new(env!("CARGO_BIN_EXE_nawa"))
        .args(["--legacy-front", "build", "selfhost/module.nw", "-o", front.to_str().unwrap()])
        .current_dir(root())
        .env("NAWA_LIBRARY", root().join("lib/Nawa"))
        .output()
        .unwrap();
    assert!(built.status.success(), "{}", text(&built.stderr));

    // What is allowed: the same on the VM and built
    let wanted = std::fs::read_to_string(here.join("main.expected")).unwrap().replace('\r', "");
    let ran = run(nawa(&front, &library, &here), &["main.nw"]);
    assert_eq!(text(&ran.stdout), wanted, "VM: {}", text(&ran.stderr));
    let program = folder.join(format!("main{}", std::env::consts::EXE_SUFFIX));
    let built = run(nawa(&front, &library, &here), &["build", "main.nw", "-o", program.to_str().unwrap()]);
    assert!(built.status.success(), "{}", text(&built.stderr));
    let ran = Command::new(&program).env("NAWA_GC_STRESS", "1").output().unwrap();
    assert_eq!(text(&ran.stdout), wanted, "built: {}", text(&ran.stderr));

    // What is refused, in the main file and in a module of the program
    let refused = [
        ("echo! clamp(1);", "clamp", "Nawa.Event"),
        ("echo! SECRET;", "SECRET", "Nawa.Event"),
        ("var p = new Pair(1, 2);", "Pair", "Nawa.Event"),
        ("var p = new Point(1, 2);", "Point", "Nawa.Event"),
        ("var m = Mode.On;", "Mode", "Nawa.Event"),
        ("var c as Count = 1;", "Count", "Nawa.Event"),
        ("var b = new Box of Int(1);", "Box", "Nawa.Event"),
        ("var h as Hidden? = null;", "Hidden", "Nawa.Event"),
        ("var f = keep;", "keep", "Nawa.Event"),
        ("echo! Nawa.Event.clamp(1);", "clamp", "Nawa.Event"),
        ("var s as Nawa.Event.Secret? = null;", "Secret", "Nawa.Event"),
        ("var f = function() as Int => SECRET;", "SECRET", "Nawa.Event"),
    ];
    for (line, name, module) in refused {
        let wanted = format!("'{name}' is private to module '{module}'");
        std::fs::write(folder.join("refused.nw"), format!("import Nawa.Event;\nfunction main() as Void\n    {line}\nend\n")).unwrap();
        let ran = run(nawa(&front, &library, &folder), &["refused.nw"]);
        assert!(!ran.status.success() && text(&ran.stderr).contains(&wanted), "{line}: {}", text(&ran.stderr));
    }
    std::fs::write(folder.join("through.nw"), "import Nawa.Event;\nfunction reach() as Int return SECRET; end\n").unwrap();
    std::fs::write(folder.join("refused.nw"), "import through;\nfunction main() as Void end\n").unwrap();
    let ran = run(nawa(&front, &library, &folder), &["refused.nw"]);
    assert!(text(&ran.stderr).contains("'SECRET' is private to module 'Nawa.Event'"), "{}", text(&ran.stderr));
    // "as" gives a library module another name; its private names stay its own
    std::fs::write(folder.join("refused.nw"), "import Nawa.IO;\nimport Nawa.Event as e;\nfunction main() as Void\n    echo! e.clamp(1);\nend\n").unwrap();
    let ran = run(nawa(&front, &library, &folder), &["refused.nw"]);
    assert!(!ran.status.success() && text(&ran.stderr).contains("'clamp' is private to module 'Nawa.Event'"), "{}", text(&ran.stderr));

    // A session reads the library by the same path
    let mut session = nawa(&front, &library, &folder);
    session.arg("repl").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = session.spawn().unwrap();
    child.stdin.take().unwrap().write_all(b"import Nawa.Event;\necho! width();\necho! SECRET;\n:quit\n").unwrap();
    let ran = child.wait_with_output().unwrap();
    assert!(text(&ran.stdout).contains("49"), "{}", text(&ran.stdout));
    let said = text(&ran.stdout) + &text(&ran.stderr);
    assert!(said.contains("'SECRET' is private to module 'Nawa.Event'"), "{said}");

    // What such a module offers may not mention its private types
    std::fs::write(library.join("Path.nw"), "private class H end\nfunction f(x as H) as Void end\n").unwrap();
    std::fs::write(folder.join("refused.nw"), "import Nawa.Path;\nfunction main() as Void end\n").unwrap();
    let ran = run(nawa(&front, &library, &folder), &["refused.nw"]);
    assert!(text(&ran.stderr).contains("public function 'f' exposes the private type 'H'"), "{}", text(&ran.stderr));
    let _ = std::fs::remove_dir_all(&folder);
}
