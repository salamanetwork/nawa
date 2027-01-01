// "--module-path": experimental "Nawa" modules from a folder of the user's
// choice. Only the front end written in Nawa has it, so a C compiler is needed
// to make that front end (NAWA_REQUIRE_CLANG makes its absence a failure).
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace('\r', "")
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn nawa(words: &[&str], front: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nawa"))
        .args(words)
        .current_dir(root())
        .env("NAWA_FRONT", front)
        .env("NAWA_LIBRARY", root().join("lib/Nawa"))
        // A value from outside must not turn the module path on
        .env("NAWA_MODULE_PATH", root().join("tests/module_path/other"))
        .output()
        .unwrap()
}

#[test]
fn experimental_modules_come_from_a_module_path() {
    let clang = std::env::var("NAWA_CLANG").unwrap_or_else(|_| "clang".into());
    if Command::new(clang).arg("--version").output().is_err() {
        assert!(std::env::var_os("NAWA_REQUIRE_CLANG").is_none(), "clang is required but is not there");
        eprintln!("skipped: no clang");
        return;
    }
    let folder = std::env::temp_dir().join(format!("nawa-module-path-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let front = folder.join(if cfg!(windows) { "front.exe" } else { "front" });
    let built = Command::new(env!("CARGO_BIN_EXE_nawa"))
        .args(["--legacy-front", "build", "selfhost/module.nw", "-o"])
        .arg(&front)
        .current_dir(root())
        .env("NAWA_LIBRARY", root().join("lib/Nawa"))
        .output()
        .unwrap();
    assert!(built.status.success(), "{}", text(&built.stderr));

    let mods = "tests/module_path/mods";
    let other = "tests/module_path/other";
    let program = "tests/module_path/program.nw";
    let wanted = std::fs::read_to_string(root().join("tests/module_path/program.expected")).unwrap().replace('\r', "");

    // On the VM: the official Json is used, and that is said
    let ran = nawa(&["--module-path", mods, program], &front);
    assert!(ran.status.success(), "{}", text(&ran.stderr));
    assert_eq!(text(&ran.stdout), wanted);
    assert!(text(&ran.stderr).contains("is not used: 'Nawa.Json' is an official module"));

    // Built
    let native = folder.join(format!("program{}", std::env::consts::EXE_SUFFIX));
    let built = nawa(&["build", "--module-path", mods, program, "-o", native.to_str().unwrap()], &front);
    assert!(built.status.success(), "{}", text(&built.stderr));
    let ran = Command::new(&native).env("NAWA_GC_STRESS", "1").output().unwrap();
    assert_eq!(text(&ran.stdout), wanted, "{}", text(&ran.stderr));

    // What is refused, and what is said about it
    let file = folder.join("case.nw");
    let refused: [(&str, &str, &[&str], &str); 7] = [
        ("import Nawa.Shapes;", "echo! new Square(1).side;", &[mods], "'side' is private"),
        ("import Nawa.Shapes;", "echo! brokenShape();", &[mods], "return sides[5];"),
        ("import Nawa.Shapes;\nfunction inUnits(v as Int) as String return \"\"; end", "", &[mods], "defined twice"),
        ("import Nawa.Units;", "", &[mods, other], "is in two module paths"),
        ("import Nawa.Local;", "", &[mods], "may import 'Nawa' modules only"),
        ("import Nawa.Shapes;", "", &[], "unknown module 'Nawa.Shapes'"),
        ("import Nawa.Missing;", "", &[mods], "unknown module 'Nawa.Missing'"),
    ];
    for (top, body, paths, said) in refused {
        std::fs::write(&file, format!("import Nawa.IO;\n{top}\nfunction main() as Void\n    {body}\nend\n")).unwrap();
        let mut words = Vec::new();
        for path in paths {
            words.extend(["--module-path", path]);
        }
        words.push(file.to_str().unwrap());
        let ran = nawa(&words, &front);
        assert!(!ran.status.success() && text(&ran.stderr).contains(said), "{top} {body}: {}", text(&ran.stderr));
    }

    // "private" means the same in an experimental module. It is written here,
    // not kept in "tests": the legacy tools that read every file there refuse it
    let secret = folder.join("secret");
    std::fs::create_dir_all(secret.join("Nawa")).unwrap();
    std::fs::write(
        secret.join("Nawa/Vault.nw"),
        "function unlocked() as Int\n    return key();\nend\nprivate function key() as Int\n    return 7;\nend\n",
    )
    .unwrap();
    for (call, said) in [("unlocked()", "7\n"), ("key()", "private to module 'Nawa.Vault'")] {
        std::fs::write(&file, format!("import Nawa.IO;\nimport Nawa.Vault;\nfunction main() as Void\n    echo! {call};\nend\n")).unwrap();
        let ran = nawa(&["--module-path", secret.to_str().unwrap(), file.to_str().unwrap()], &front);
        let heard = text(&ran.stdout) + &text(&ran.stderr);
        assert!(heard.contains(said), "{call}: {heard}");
    }

    // The same folder written twice is one; after the file, words are the program's
    std::fs::write(&file, "import Nawa.IO;\nimport Nawa.Units;\nfunction main(args as Array of String) as Void\n    echo! inUnits(args.length);\nend\n").unwrap();
    let twice = format!("{mods}/");
    let ran = nawa(&["--module-path", mods, "--module-path", &twice, file.to_str().unwrap(), "--module-path", other], &front);
    assert_eq!(text(&ran.stdout), "2 cm2\n", "{}", text(&ran.stderr));

    let ran = nawa(&["--legacy-front", "--module-path", mods, program], &front);
    assert!(text(&ran.stderr).contains("needs the front end written in Nawa"));
    let ran = nawa(&["--module-path", "tests/nothing-here", program], &front);
    assert!(text(&ran.stderr).contains("is not a folder"));
    let _ = std::fs::remove_dir_all(&folder);
}
