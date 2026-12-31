// Libraries that C calls ("@export", docs/en/EXPORTS-RFC.md): the object, the
// header and the shared library of tests/library/lib.nw, used by C hosts on
// Linux and Windows. Each way a host can misuse a library is a process of its own
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn clang() -> String {
    std::env::var("NAWA_CLANG").unwrap_or_else(|_| "clang".into())
}

// A tool of the same LLVM: "clang-23" goes with "llvm-nm-23", "x/clang.exe"
// with "x/llvm-nm"
fn llvm_tool(name: &str) -> String {
    let clang = clang();
    let path = Path::new(&clang);
    let file = path.file_stem().unwrap().to_string_lossy();
    let version = file.strip_prefix("clang").unwrap_or("");
    match path.parent().filter(|p| !p.as_os_str().is_empty()) {
        Some(folder) => folder.join(format!("{name}{version}")).display().to_string(),
        None => format!("{name}{version}"),
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace('\r', "")
}

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn run(mut command: Command) -> Output {
    let shown = format!("{command:?}");
    let out = command.stdin(Stdio::null()).output().unwrap_or_else(|e| panic!("{shown}: {e}"));
    assert!(out.status.success(), "{shown}\n{}\n{}", text(&out.stdout), text(&out.stderr));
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

    fn nawa(&self, words: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_nawa"))
            .args(words)
            .current_dir(root())
            .env("NAWA_FRONT", &self.front)
            .env("NAWA_LIBRARY", root().join("lib/Nawa"))
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }

    fn built(&self, words: &[&str]) {
        let out = self.nawa(words);
        assert!(out.status.success(), "{words:?}\n{}", text(&out.stderr));
    }

    fn clang(&self, words: &[&str]) {
        let mut command = Command::new(clang());
        command.args(words).current_dir(root()).args(["-I", &self.at("")]);
        run(command);
    }

    /// The host, linked as the documents say: its own files, the library's
    /// object, then what "nawa setup" wrote
    fn host(&self, name: &str, files: &[&str]) -> String {
        let program = self.at(&format!("{name}{}", std::env::consts::EXE_SUFFIX));
        let setup = std::fs::read_to_string(self.at("home/host.args")).unwrap();
        let runtime = self.at(if cfg!(windows) { "home/nawart.lib" } else { "home/libnawart.a" });
        let mut words: Vec<&str> = files.to_vec();
        words.push(&runtime);
        words.extend(setup.lines());
        words.extend(["-o", &program]);
        if !cfg!(windows) {
            words.push("-lpthread");
        }
        self.clang(&words);
        program
    }
}

/// Runs one mode of a host: what it wrote, and whether it ended well
fn host(program: &str, words: &[&str], settings: &[(&str, &str)]) -> (bool, String) {
    let mut command = Command::new(program);
    command.args(words).stdin(Stdio::null());
    for (name, value) in settings {
        command.env(name, value);
    }
    let out = command.output().unwrap();
    (out.status.success(), text(&out.stdout) + &text(&out.stderr))
}

// The ways a host may not use a library, or a NAWA function may fail: the
// process ends, with these words
const FATAL: [(&str, &str); 13] = [
    ("before", "call of 'echo_int32' before the library's init"),
    ("after", "after the library's shutdown"),
    ("wrong-thread", "from a thread that does not own the library"),
    ("reentry", "while the library is already running"),
    ("init-export", "while the library is already running"),
    ("null", "call of 'shift_point' with NULL as argument 1"),
    ("not-a-character", "lib.nw:"),
    ("range", "index 3 is out of range"),
    ("overflow", "does not fit in Int32"),
    ("deep", "stack overflow"),
    ("memory", "memory"),
    ("double-free", "lib.nw:"),
    ("own-as-foreign", "lib.nw:"),
];

#[test]
fn libraries_for_c() {
    if Command::new(clang()).arg("--version").output().is_err() {
        assert!(std::env::var_os("NAWA_REQUIRE_CLANG").is_none(), "clang is needed");
        return;
    }
    let scratch = std::env::temp_dir().join(format!("nawa-library-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    let front = scratch.join(format!("nawa-front{}", std::env::consts::EXE_SUFFIX));
    let mut command = Command::new(env!("CARGO_BIN_EXE_nawa"));
    command.args(["--legacy-front", "build", "selfhost/module.nw", "-o"]).arg(&front).current_dir(root());
    run(command);
    let built = Built { scratch, front };
    let source = "tests/library/lib.nw";

    refusals(&built);
    headers(&built);

    // The object and the header
    let object = built.at(if cfg!(windows) { "lib.obj" } else { "lib.o" });
    let header = built.at("lib.h");
    built.built(&["build", source, "--emit-object", "-o", &object, "--emit-header", &header]);
    built.built(&["setup", &built.at("home")]);
    let said = std::fs::read_to_string(&header).unwrap();
    assert!(said.contains("ENDS THE WHOLE HOST") && said.contains("int32_t lib_init(void);"), "{said}");
    // The header is C and C++, without one warning
    for (language, standard) in [("c", "-std=c11"), ("c++", "-std=c++17")] {
        built.clang(&["-x", language, standard, "-Wall", "-Wextra", "-Werror", "-fsyntax-only", &header]);
    }
    let host_object = built.at("host.o");
    built.clang(&["-std=c11", "-Wall", "-Wextra", "-Werror", "-D_CRT_SECURE_NO_WARNINGS", "-O1", "-c",
                  "tests/library/host.c", "-o", &host_object]);
    let program = built.host("host", &[&host_object, &object]);
    uses(&program);
    // Every object moved or freed too early shows under this setting
    let (ok, said) = host(&program, &["values", "2000"], &[("NAWA_GC_STRESS", "1")]);
    assert!(ok && said.contains("values ok"), "{said}");

    // A header alone makes no other file, and an object alone no program
    let alone = built.at("alone.h");
    built.built(&["build", source, "--emit-header", &alone, "--library-name", "lib"]);
    assert_eq!(std::fs::read_to_string(&alone).unwrap(), std::fs::read_to_string(&header).unwrap());
    assert!(!root().join("lib.o").exists() && !root().join("lib").join("lib.o").exists());

    // A C++ program calls the library too: the header's "extern C" must link
    let cpp = built.at("cpp.o");
    built.clang(&["-x", "c++", "-std=c++17", "-Wall", "-Wextra", "-Werror", "-c", "tests/library/host.cpp",
                  "-o", &cpp]);
    let again = built.at("again-static.o");
    built.clang(&["-O1", "-c", "tests/library/again.c", "-o", &again]);
    let program = built.host("cpp", &[&cpp, &again, &object]);
    let (ok, said) = host(&program, &[], &[]);
    assert!(ok && said.contains("c++ ok"), "{said}");

    checked_memory(&built, &host_object);
    other_runtime(&built, &host_object, &object);
    shared(&built, &host_object);
    by_nawac(&built, &header);
    example(&built);
    let _ = std::fs::remove_dir_all(&built.scratch);
}

// What each mode of host.c must show
fn uses(program: &str) {
    let (ok, said) = host(program, &["values"], &[]);
    assert!(ok, "{said}");
    for line in ["said 7", "values ok"] {
        assert!(said.contains(line), "{said}");
    }
    let (ok, said) = host(program, &["threads"], &[]);
    assert!(ok && said.contains("threads ok"), "{said}");
    let (ok, said) = host(program, &["init-init"], &[]);
    assert!(ok && said.contains("init-init ok"), "{said}");
    // A small stack of a host thread: the calls fit in it, or "init" says no
    let (ok, said) = host(program, &["stack", "262144"], &[]);
    assert!(ok && said.contains("stack ok"), "{said}");
    let (ok, said) = host(program, &["stack", "65536"], &[]);
    assert!(ok && (said.contains("stack ok") || said.contains("no stack")), "{said}");
    let (ok, said) = host(program, &["stack", "262144", "1000000"], &[]);
    assert!(!ok && said.contains("stack overflow"), "{said}");
    for (mode, words) in FATAL {
        let settings: &[(&str, &str)] =
            if mode == "memory" { &[("NAWA_MAX_MEMORY", "20000000")] } else { &[] };
        let (ok, said) = host(program, &[mode], settings);
        assert!(!ok && said.contains(words) && !said.contains("NOT REFUSED"), "{mode}: {said}");
    }
}

// "--check-memory" holds for a library too: a block not freed is told of
fn checked_memory(built: &Built, host_object: &str) {
    let object = built.at(if cfg!(windows) { "checked.obj" } else { "checked.o" });
    built.built(&["build", "tests/library/lib.nw", "--emit-object", "-o", &object, "--check-memory",
                  "--library-name", "lib"]);
    let program = built.host("checked", &[host_object, &object]);
    let (ok, said) = host(&program, &["leak"], &[]);
    assert!(ok && said.contains("leak"), "{said}");
    let (ok, said) = host(&program, &["double-free"], &[]);
    assert!(!ok, "{said}");
}

// An object linked with a runtime it was not made for: the link fails, and
// names what is missing
fn other_runtime(built: &Built, host_object: &str, object: &str) {
    let other = built.at(if cfg!(windows) { "other.lib" } else { "libother.a" });
    let mut rustc = Command::new(std::env::var("RUSTC").unwrap_or_else(|_| "rustc".into()));
    rustc
        .args(["--edition", "2021", "--crate-name", "nawart", "--crate-type", "staticlib",
               "-C", "panic=abort", "runtime/lib.rs", "-o", &other])
        .env("NAWA_RT_ABI", "another")
        .current_dir(root());
    run(rustc);
    let setup = std::fs::read_to_string(built.at("home/host.args")).unwrap();
    let out = Command::new(clang())
        .args([host_object, object, &other])
        .args(setup.lines())
        .args(["-o", &built.at("mismatched")])
        .current_dir(root())
        .output()
        .unwrap();
    let said = text(&out.stdout) + &text(&out.stderr);
    assert!(!out.status.success() && said.contains("nawa_rt_abi_"), "{said}");
}

// The names a shared library shows
fn symbols(library: &str) -> Vec<String> {
    let mut command;
    if cfg!(windows) {
        command = Command::new(llvm_tool("llvm-readobj"));
        command.arg("--coff-exports");
    } else {
        command = Command::new(llvm_tool("llvm-nm"));
        command.args(["-D", "--defined-only"]);
    }
    command.arg(library);
    let listed = text(&run(command).stdout);
    let mut shown: Vec<String> = listed
        .lines()
        .filter_map(|line| {
            if cfg!(windows) {
                line.trim().strip_prefix("Name: ").map(str::to_string)
            } else {
                line.split_whitespace().nth(2).map(str::to_string)
            }
        })
        .filter(|name| !name.is_empty())
        .collect();
    shown.sort();
    shown
}

// The shared library shows its exports, init and shutdown, and nothing else
fn shared(built: &Built, host_object: &str) {
    let again = built.at(if cfg!(windows) { "again.obj" } else { "again.o" });
    let mut words = vec!["-O1", "-c", "tests/library/again.c", "-o", &again];
    if !cfg!(windows) {
        words.push("-fPIC");
    }
    built.clang(&words);
    let library = built.at(if cfg!(windows) { "lib.dll" } else { "liblib.so" });
    built.built(&["build", "tests/library/lib.nw", "--shared", "-o", &library, "--link", &again,
                  "--library-name", "lib"]);

    let header = std::fs::read_to_string(built.at("lib.h")).unwrap();
    let mut wanted: Vec<String> = header
        .lines()
        .filter(|line| line.ends_with(");") && !line.starts_with("NAWA_CHECK"))
        .map(|line| {
            let before = line.split('(').next().unwrap();
            before.rsplit([' ', '*']).next().unwrap().to_string()
        })
        .collect();
    wanted.sort();
    let shown = symbols(&library);
    assert_eq!(shown, wanted);

    // A host that calls "host_again" itself cannot give it to the library, so
    // the values are tried with the small one linked into it: every mode that
    // does not need the host's own
    let caller = built.at("shared.c");
    std::fs::write(&caller, "#include \"lib.h\"\n#include <stdio.h>\nint main(void) {\n\
        if (lib_init() != NAWA_OK || call_host(41) != 42 || add32(2, 3) != 5 || churn(100) != 7 + 12) return 1;\n\
        if (lib_shutdown() != NAWA_OK) return 2;\n puts(\"shared ok\"); return 0; }\n").unwrap();
    let program = built.at(&format!("shared{}", std::env::consts::EXE_SUFFIX));
    let link = if cfg!(windows) { built.at("lib.lib") } else { library.clone() };
    let search = format!("-Wl,-rpath,{}", built.at(""));
    let mut words = vec![caller.as_str(), link.as_str(), "-o", program.as_str()];
    if !cfg!(windows) {
        words.push(&search);
    }
    built.clang(&words);
    let (ok, said) = host(&program, &[], &[]);
    assert!(ok && said.contains("shared ok"), "{said}");
    let _ = host_object;

    let unload = built.at(&format!("unload{}", std::env::consts::EXE_SUFFIX));
    let mut words = vec!["tests/library/unload.c", "-D_CRT_SECURE_NO_WARNINGS", "-o", &unload];
    if !cfg!(windows) {
        words.push("-ldl");
    }
    built.clang(&words);
    let (ok, said) = host(&unload, &[&library], &[]);
    assert!(ok && said.contains("stays"), "{said}");
}

// The compiler written in Nawa builds the same library without "nawa"
fn by_nawac(built: &Built, header: &str) {
    let nawac = built.at(&format!("nawac{}", std::env::consts::EXE_SUFFIX));
    built.built(&["--legacy-front", "build", "selfhost/nawac.nw", "-o", &nawac]);
    let object = built.at(if cfg!(windows) { "nawac.obj" } else { "nawac.o" });
    let theirs = built.at("nawac.h");
    let mut command = Command::new(&nawac);
    command
        .args(["tests/library/lib.nw", "--emit-object", "-o", &object, "--emit-header", &theirs,
               "--library-name", "lib"])
        .env("NAWA_HOME", built.at("home"))
        .current_dir(root());
    run(command);
    assert_eq!(text(&std::fs::read(&theirs).unwrap()), text(&std::fs::read(header).unwrap()));
    let program = built.host("by-nawac", &[&built.at("host.o"), &object]);
    let (ok, said) = host(&program, &["values", "1000"], &[]);
    assert!(ok && said.contains("values ok"), "{said}");

    let again = built.at(if cfg!(windows) { "again.obj" } else { "again.o" });
    let folder = built.scratch.join("nawac-shared");
    std::fs::create_dir_all(&folder).unwrap();
    let library = folder.join(if cfg!(windows) { "lib.dll" } else { "liblib.so" }).display().to_string();
    let mut command = Command::new(&nawac);
    command
        .args(["tests/library/lib.nw", "--shared", "-o", &library, "--library-name", "lib", "--link", &again])
        .env("NAWA_HOME", built.at("home"))
        .current_dir(root());
    run(command);
    assert_eq!(symbols(&library), symbols(&built.at(if cfg!(windows) { "lib.dll" } else { "liblib.so" })));
    let program = folder.join(format!("shared{}", std::env::consts::EXE_SUFFIX)).display().to_string();
    let link = if cfg!(windows) { folder.join("lib.lib").display().to_string() } else { library.clone() };
    let search = format!("-Wl,-rpath,{}", folder.display());
    let caller = built.at("shared.c");
    let mut words = vec![caller.as_str(), link.as_str(), "-o", program.as_str()];
    if !cfg!(windows) {
        words.push(&search);
    }
    built.clang(&words);
    let (ok, said) = host(&program, &[], &[]);
    assert!(ok && said.contains("shared ok"), "{said}");
}

// Parameter names that C could not have are changed, deterministically, and the
// header is then C and C++ on its own
fn headers(built: &Built) {
    let source = built.at("names.nw");
    std::fs::write(&source, "import Nawa.FFI;\nimport Nawa.Types.*;\n\
        native record Point(x as Int32);\n\
        @export\nfunction first(argument1 as Int, int as Int)\nend\n\
        @export\nunsafe function second(Point as Int, p as Pointer of Point)\nend\n\
        @export\nfunction third(SIZE_MAX as Int, errno as Int, argument0 as Int)\nend\n").unwrap();
    let header = built.at("names.h");
    built.built(&["build", &source, "--emit-header", &header]);
    let said = std::fs::read_to_string(&header).unwrap();
    for line in [
        "void first(int64_t argument1, int64_t argument1_);",
        "void second(int64_t argument0, Point *p);",
        "void third(int64_t argument0_, int64_t argument1, int64_t argument0);",
    ] {
        assert!(said.contains(line), "{line}\n{said}");
    }
    for (language, standard) in [("c", "-std=c11"), ("c++", "-std=c++17")] {
        built.clang(&["-x", language, standard, "-Wall", "-Wextra", "-Werror", "-fsyntax-only", &header]);
    }
    runtime_names_are_taken(built);
}

// Whatever the runtime imports or gives under a plain name cannot be the symbol
// of an export: selfhost/Export.nw holds the list
fn runtime_names_are_taken(built: &Built) {
    if !cfg!(target_os = "linux") {
        return;
    }
    built.built(&["setup", &built.at("names-home")]);
    let mut command = Command::new(llvm_tool("llvm-nm"));
    command.arg(built.at("names-home/libnawart.a"));
    let listed = text(&run(command).stdout);
    let table = std::fs::read_to_string(root().join("selfhost/Export.nw")).unwrap();
    let taken: std::collections::HashSet<&str> = table.split([' ', '"']).collect();
    let mut missing: Vec<&str> = listed
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace().rev();
            let (name, kind) = (parts.next()?, parts.next()?);
            // Imported, or visible to the linker
            let seen = kind == "U" || "TDBRW".contains(kind);
            let plain = !name.starts_with('_') && !name.starts_with("nawa_") && !name.contains(['$', '.']);
            (seen && plain && !taken.contains(name)).then_some(name)
        })
        .collect();
    missing.sort_unstable();
    missing.dedup();
    assert!(missing.is_empty(), "add to 'libraryText' of selfhost/Export.nw: {missing:?}");
}

// What cannot be a library, and what only a library may have
fn refusals(built: &Built) {
    let wrong = built.at("wrong.nw");
    let cases = std::fs::read_to_string(root().join("tests/library/mistakes.txt")).unwrap().replace('\r', "");
    for case in cases.split("---\n") {
        let first = case.lines().next().unwrap();
        let said = first.strip_prefix("// ").unwrap();
        std::fs::write(&wrong, case).unwrap();
        let object = built.at("wrong.o");
        let out = built.nawa(&["build", &wrong, "--emit-object", "-o", &object]);
        let report = text(&out.stderr);
        assert!(!out.status.success() && report.contains(said), "{case}\n{report}");
        assert!(!Path::new(&object).exists(), "{case}");
    }
    // Every other way of running a program refuses "@export" too
    std::fs::write(&wrong, "@export\nfunction f(a as Int) as Int\n    return a;\nend\n").unwrap();
    let program = built.at("wrong-program");
    for words in [vec![wrong.as_str()], vec!["test", &wrong], vec!["build", &wrong, "-o", &program]] {
        let out = built.nawa(&words);
        assert!(!out.status.success() && text(&out.stderr).contains("needs a library build"), "{words:?}");
    }
    // The legacy front end says why, and the interactive session refuses too
    let out = built.nawa(&["--legacy-front", &wrong]);
    let report = text(&out.stderr);
    assert!(!out.status.success() && report.contains("not supported by the legacy front end"), "{report}");
    let mut repl = Command::new(env!("CARGO_BIN_EXE_nawa"))
        .arg("repl")
        .current_dir(root())
        .env("NAWA_FRONT", &built.front)
        .env("NAWA_LIBRARY", root().join("lib/Nawa"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    use std::io::Write;
    repl.stdin.take().unwrap().write_all(b"@export\nfunction f(a as Int) as Int\n    return a;\nend\n").unwrap();
    let out = repl.wait_with_output().unwrap();
    let report = text(&out.stdout) + &text(&out.stderr);
    assert!(report.contains("needs a library build"), "{report}");
    let header = built.at("wrong.h");
    for (words, said) in [
        (vec!["--emit-object", "--shared"], "ask for one"),
        (vec!["--emit-object", "--link", "m"], "'--link' goes with '--shared'"),
        (vec!["--emit-object", "--emit-llvm"], "'--emit-llvm' is for a program"),
        (vec!["--emit-header", &header, "-o", &program], "'-o' names an object"),
        (vec!["--emit-object", "--library-name", "1x"], "cannot name a library"),
        (vec!["--library-name", "x"], "goes with"),
        (vec!["--emit-header", &wrong], "is the source file"),
    ] {
        let mut all = vec!["build", wrong.as_str()];
        all.extend(words);
        let out = built.nawa(&all);
        assert!(!out.status.success() && text(&out.stderr).contains(said), "{all:?}\n{}", text(&out.stderr));
    }
}

// examples/clibrary, built as its README says
fn example(built: &Built) {
    let object = built.at(if cfg!(windows) { "shapes.obj" } else { "shapes.o" });
    built.built(&["build", "examples/clibrary/shapes.nw", "--emit-object", "-o", &object, "--emit-header",
                  &built.at("shapes.h")]);
    let program = built.host("shapes", &["examples/clibrary/main.c", &object, "-D_CRT_SECURE_NO_WARNINGS"]);
    let (ok, said) = host(&program, &[], &[]);
    let readme = std::fs::read_to_string(root().join("examples/clibrary/README.md")).unwrap().replace('\r', "");
    let wanted = readme.split("```text\n").nth(1).unwrap().split("```").next().unwrap();
    assert!(ok && said == wanted, "{said}");
}
