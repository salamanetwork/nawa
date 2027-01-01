// C calls NAWA functions, and NAWA calls C function pointers (FFI Phase 3).
// Only built programs have this, so a C compiler is needed (NAWA_REQUIRE_CLANG
// makes its absence a failure). The C side is in tests/native/callbacks.
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace('\r', "")
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn tool(variable: &str, plain: &str) -> String {
    std::env::var(variable).unwrap_or_else(|_| plain.into())
}

fn clang() -> String {
    tool("NAWA_CLANG", "clang")
}

// "clang-23" goes with "clang++-23", "x/clang.exe" with "x/clang++.exe"
fn clang_cpp() -> String {
    let clang = clang();
    let path = Path::new(&clang);
    let file = path.file_name().unwrap().to_string_lossy().replacen("clang", "clang++", 1);
    match path.parent().filter(|p| !p.as_os_str().is_empty()) {
        Some(folder) => folder.join(file).display().to_string(),
        None => file,
    }
}

fn run(command: &mut Command) -> Output {
    let out = command.current_dir(root()).stdin(Stdio::null()).output().unwrap();
    assert!(out.status.success(), "{command:?}\n{}{}", text(&out.stdout), text(&out.stderr));
    out
}

struct Built {
    scratch: PathBuf,
    front: PathBuf,
}

impl Built {
    fn at(&self, name: &str) -> String {
        self.scratch.join(name).display().to_string()
    }

    fn nawa(&self, words: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_nawa"));
        command
            .args(words)
            .current_dir(root())
            .env("NAWA_FRONT", &self.front)
            .env("NAWA_LIBRARY", root().join("lib/Nawa"))
            .stdin(Stdio::null());
        command
    }

    /// Builds "source" (a text) with the C functions of host.c: the program,
    /// or what the compiler said
    fn program(&self, source: &str, object: &str, more: &[&str]) -> Result<String, String> {
        let file = self.at("case.nw");
        std::fs::write(&file, source).unwrap();
        let program = self.at(&format!("case{}", std::env::consts::EXE_SUFFIX));
        let mut words = vec!["build", &file, "-o", &program, "--link", object];
        words.extend(more);
        let out = self.nawa(&words).output().unwrap();
        if out.status.success() { Ok(program) } else { Err(text(&out.stderr)) }
    }
}

fn ran(program: &str, stress: bool) -> (bool, String) {
    let mut command = Command::new(program);
    if stress {
        command.env("NAWA_GC_STRESS", "1");
    }
    let out = command.stdin(Stdio::null()).output().unwrap();
    (out.status.success(), text(&out.stdout) + &text(&out.stderr))
}

const DECLARED: &str = "import Nawa.IO;
external function keep_it(f as external function(context) as Int, data as context);
external function call_kept() as Int;
external function from_thread(f as external function(context) as Int, data as context);
external function maybe(f as external function(context) as Int, data as context) as Int;
external function apply(f as external function(Int) as Int, value as Int) as Int;
";

#[test]
fn c_calls_nawa_functions() {
    if Command::new(clang()).arg("--version").output().is_err() {
        assert!(std::env::var_os("NAWA_REQUIRE_CLANG").is_none(), "clang is needed");
        return;
    }
    let scratch = std::env::temp_dir().join(format!("nawa-foreign-callbacks-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    let front = scratch.join(format!("nawa-front{}", std::env::consts::EXE_SUFFIX));
    run(Command::new(env!("CARGO_BIN_EXE_nawa"))
        .args(["--legacy-front", "build", "selfhost/module.nw", "-o"])
        .arg(&front)
        .env("NAWA_LIBRARY", root().join("lib/Nawa")));
    let built = Built { scratch, front };

    let object = built.at(if cfg!(windows) { "host.obj" } else { "host.o" });
    run(Command::new(clang()).args([
        "-std=c11", "-Wall", "-Wextra", "-Werror", "-D_CRT_SECURE_NO_WARNINGS", "-O1", "-c",
        "tests/native/callbacks/host.c", "-o", &object,
    ]));

    // Everything that works, plain, with a collection at every allocation, and
    // with the memory checks
    let wanted = std::fs::read_to_string(root().join("tests/native/callbacks/main.expected")).unwrap().replace('\r', "");
    for more in [&[][..], &["--check-memory"][..]] {
        let program = built.at(&format!("main{}{}", more.len(), std::env::consts::EXE_SUFFIX));
        let mut words = vec!["build", "tests/native/callbacks/main.nw", "-o", &program, "--link", &object];
        words.extend(more);
        run(&mut built.nawa(&words));
        for stress in [false, true] {
            assert_eq!(ran(&program, stress), (true, wanted.clone()), "{more:?} stress={stress}");
        }
    }

    // Used wrongly while running: a message, and the program ends
    let when_run: [(&str, &str); 4] = [
        ("function main()\n unsafe\n keep_it(function() as Int return 1; end);\n echo! call_kept();\n end\nend",
         "after its foreign call had returned"),
        ("function main()\n unsafe\n from_thread(function() as Int return 1; end);\n end\n echo! \"after\";\nend",
         "from another thread"),
        ("function waits() as Int\n var c = new Channel of Int();\n return c.receive() ?? 0;\nend\n\
          function main()\n unsafe\n echo! maybe(function() as Int return waits(); end);\n end\nend",
         "a C callback cannot wait"),
        ("function one(v as Int) as Int\n var a = [1];\n return a[v];\nend\n\
          function main()\n unsafe\n echo! apply(one, 5);\n end\nend",
         "index 5 is out of range"),
    ];
    for (source, said) in when_run {
        let program = built.program(&format!("{DECLARED}{source}\n"), &object, &[]).unwrap();
        let (ok, heard) = ran(&program, false);
        assert!(!ok && heard.contains(said) && !heard.contains("after\n"), "{source}\n{heard}");
    }

    // Refused by the compiler
    let refused: [(&str, &str); 8] = [
        ("function main()\n var c = new Channel of Int();\n unsafe\n echo! maybe(function() as Int return c.receive() ?? 0; end);\n end\nend",
         "'.receive' would let another task run"),
        ("function main()\n unsafe\n echo! maybe(function() as Int\n Time.sleep(1);\n return 1;\n end);\n end\nend",
         "'Time.sleep' would let another task run"),
        ("function main()\n var k = 1;\n unsafe\n echo! apply(function(v) => v + k, 2);\n end\nend",
         "only where the callback's type has a 'context'"),
        ("function bad(v as Int) as Bool\n return true;\nend\nfunction main()\n unsafe\n echo! apply(bad, 2);\n end\nend",
         "does not match the C function pointer"),
        ("class Bad inherits Error\nend\nfunction bad(v as Int) as Int throws Bad\n return v;\nend\n\
          function main()\n unsafe\n echo! apply(bad, 2);\n end\nend",
         "no error crosses into C"),
        ("external function f(g as external function(context) as Int);\nfunction main()\nend",
         "needs a parameter 'as context'"),
        ("external function f(g as external function(String) as Int);\nfunction main()\nend",
         "cannot take String"),
        ("external function f(a as external function(context), d as context);\nfunction main()\nend",
         "expected 'as'"),
    ];
    for (source, said) in refused {
        let heard = built.program(&format!("{DECLARED}{source}\n"), &object, &[]).unwrap_err();
        assert!(heard.contains(said), "{source}\n{heard}");
    }
    // The VM has no C
    let file = built.at("vm.nw");
    std::fs::write(&file, format!("{DECLARED}function main()\nend\n")).unwrap();
    let out = built.nawa(&[&file]).output().unwrap();
    assert!(text(&out.stderr).contains("built programs"), "{}", text(&out.stderr));

    // A library: a C++ program gives it its own function, and it gives C one
    let library = built.at(if cfg!(windows) { "steps.obj" } else { "steps.o" });
    let header = built.at("steps.h");
    run(&mut built.nawa(&["build", "tests/native/callbacks/steps.nw", "--emit-object", "--library-name", "steps",
                          "-o", &library, "--emit-header", &header]));
    run(&mut built.nawa(&["setup", &built.at("home")]));
    let client = built.at("client.o");
    run(Command::new(clang_cpp()).args([
        "-std=c++17", "-Wall", "-Wextra", "-Werror", "-I", &built.at(""), "-c",
        "tests/native/callbacks/client.cpp", "-o", &client,
    ]));
    let program = built.at(&format!("client{}", std::env::consts::EXE_SUFFIX));
    let setup = std::fs::read_to_string(built.at("home/host.args")).unwrap();
    let runtime = built.at(if cfg!(windows) { "home/nawart.lib" } else { "home/libnawart.a" });
    let mut link = Command::new(clang_cpp());
    link.args([&client, &object, &library, &runtime]).args(setup.lines()).args(["-o", &program]);
    if !cfg!(windows) {
        link.arg("-lpthread");
    }
    run(&mut link);
    for stress in [false, true] {
        assert_eq!(ran(&program, stress), (true, "10 10 406\n".to_string()), "stress={stress}");
    }
    let _ = std::fs::remove_dir_all(&built.scratch);
}
