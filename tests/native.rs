// Native types and native memory: built programs only, by the front end in Nawa.
// Every "tests/native/x.nw" is built and run, and must write "x.expected". A C
// program says what the layout of the same records is. "mistakes.txt" holds
// programs that must be refused, each with a part of what is said on top.
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn clang() -> String {
    std::env::var("NAWA_CLANG").unwrap_or_else(|_| "clang".into())
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace('\r', "")
}

struct Built {
    scratch: PathBuf,
    front: PathBuf,
}

impl Built {
    fn nawa(&self, words: &[&str]) -> Output {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        Command::new(env!("CARGO_BIN_EXE_nawa"))
            .args(words)
            .current_dir(root)
            .env("NAWA_FRONT", &self.front)
            .env("NAWA_LIBRARY", root.join("lib/Nawa"))
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }

    fn program(&self, source: &str) -> (Output, PathBuf) {
        let program = self.scratch.join(format!("program{}", std::env::consts::EXE_SUFFIX));
        let _ = std::fs::remove_file(&program);
        let out = self.nawa(&["build", source, "-o", program.to_str().unwrap()]);
        (out, program)
    }
}

// How a narrow argument or result is widened is part of the C ABI of a platform.
// Where clang, for this machine, says "signext" or "zeroext", NAWA says the same.
// The values themselves are compared with C's on every platform (ffi.nw)
fn extensions_agree(built: &Built, source: &str) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let in_c = built.scratch.join("ffi-c.ll");
    let made = Command::new(clang()).args(["-S", "-emit-llvm", "-O0", "tests/native/ffi.c", "-o"]).arg(&in_c)
        .current_dir(root).output().unwrap();
    assert!(made.status.success(), "{}", text(&made.stderr));
    let in_nawa = built.scratch.join("ffi-nawa.ll");
    let made = built.nawa(&["build", source, "--emit-llvm", "-o", in_nawa.to_str().unwrap()]);
    assert!(made.status.success(), "{}", text(&made.stderr));
    let c = widenings(&std::fs::read_to_string(in_c).unwrap(), "define ");
    let nawa = widenings(&std::fs::read_to_string(in_nawa).unwrap(), "declare ");
    let mut compared = 0;
    for (name, said) in &nawa {
        let Some(wanted) = c.get(name) else { continue };
        assert_eq!(said.len(), wanted.len(), "{name}");
        for (at, (mine, theirs)) in said.iter().zip(wanted).enumerate() {
            if !theirs.is_empty() {
                assert_eq!(mine, theirs, "{name}: position {at} (0 is the result)");
                compared += 1;
            }
        }
    }
    // The C convention of Windows does not ask a caller to widen, and clang says
    // so for few positions there: what it does say must still agree
    let least = if cfg!(windows) { 1 } else { 10 };
    assert!(compared >= least, "only {compared} extensions compared");
}

// For each function: the extension of its result, then of each parameter
fn widenings(ir: &str, start: &str) -> std::collections::HashMap<String, Vec<&'static str>> {
    let extension = |part: &str| match () {
        _ if part.contains("signext") => "signext",
        _ if part.contains("zeroext") => "zeroext",
        _ => "",
    };
    ir.lines()
        .filter_map(|line| {
            let line = line.strip_prefix(start)?;
            let (before, after) = line.split_once('@')?;
            let (name, rest) = after.split_once('(')?;
            let mut found = vec![extension(before)];
            let params = rest.split_once(')')?.0;
            found.extend(params.split(',').filter(|p| !p.trim().is_empty()).map(extension));
            Some((name.trim_matches('"').to_string(), found))
        })
        .collect()
}

#[test]
fn native_types() {
    if Command::new(clang()).arg("--version").output().is_err() {
        assert!(std::env::var_os("NAWA_REQUIRE_CLANG").is_none(), "clang is needed");
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let scratch = std::env::temp_dir().join(format!("nawa-native-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    let front = scratch.join(format!("nawa-front{}", std::env::consts::EXE_SUFFIX));
    let made = Command::new(env!("CARGO_BIN_EXE_nawa"))
        .args(["--legacy-front", "build", "selfhost/module.nw", "-o"])
        .arg(&front)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(made.status.success(), "{}", text(&made.stderr));
    let built = Built { scratch, front };

    // The layout of C, for the same records
    let in_c = built.scratch.join(format!("layout-c{}", std::env::consts::EXE_SUFFIX));
    let made = Command::new(clang()).arg("tests/native/layout.c").arg("-o").arg(&in_c)
        .current_dir(root).output().unwrap();
    assert!(made.status.success(), "{}", text(&made.stderr));
    let said_c = text(&Command::new(&in_c).output().unwrap().stdout);
    let expected = std::fs::read_to_string(root.join("tests/native/layout.expected")).unwrap();
    assert!(!said_c.is_empty() && expected.replace('\r', "").starts_with(&said_c), "C says:\n{said_c}");

    let mut programs: Vec<PathBuf> = std::fs::read_dir(root.join("tests/native")).unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "nw"))
        .collect();
    programs.sort();
    for source in programs {
        let name = source.to_str().unwrap();
        // "ffi.nw" calls "ffi.c", which is compiled and linked with it
        let program = built.scratch.join(format!("program{}", std::env::consts::EXE_SUFFIX));
        let mut words = vec!["build", name, "-o", program.to_str().unwrap()];
        // "ffi.nw" calls "ffi.c": a program with a C file of its name (layout.c is
        // a program of its own) has it compiled and linked with it
        let c = source.with_extension("c");
        let object = built.scratch.join(format!("{}.o", source.file_stem().unwrap().to_str().unwrap()));
        if c.exists() && source.file_stem().is_some_and(|s| s != "layout") {
            let made = Command::new(clang()).args(["-c", "-O2"]).arg(&c).arg("-o").arg(&object)
                .current_dir(root).output().unwrap();
            assert!(made.status.success(), "{}", text(&made.stderr));
            words.extend(["--link", object.to_str().unwrap()]);
        }
        let out = built.nawa(&words);
        assert!(out.status.success(), "{name}: {}", text(&out.stderr));
        let ran = Command::new(&program).current_dir(&built.scratch).output().unwrap();
        let wanted = std::fs::read_to_string(source.with_extension("expected")).unwrap();
        assert_eq!(text(&ran.stdout), wanted.replace('\r', ""), "{name}: {}", text(&ran.stderr));
        // What goes to C and back stays right when every allocation collects
        if c.exists() {
            let ran = Command::new(&program).env("NAWA_GC_STRESS", "1").output().unwrap();
            assert_eq!(text(&ran.stdout), wanted.replace('\r', ""), "{name}: {}", text(&ran.stderr));
        }
        if source.file_stem().is_some_and(|s| s == "ffi") {
            extensions_agree(&built, name);
        }
        // "pointer()" and "at()" of a ForeignSlice look at the address again,
        // checked or not. NAWA can only be given an address of C by the
        // allocator, which no test can count on: see that the call is there
        if source.file_stem().is_some_and(|s| s == "empty") {
            let ir = built.scratch.join("empty.ll");
            let out = built.nawa(&["build", name, "--emit-llvm", "-o", ir.to_str().unwrap()]);
            assert!(out.status.success(), "{}", text(&out.stderr));
            let ir = std::fs::read_to_string(&ir).unwrap();
            assert!(ir.contains("call void @nawa_rt_native_foreign_pointer("), "{name}");
        }
        // The VM has no native memory, and says so
        let on_vm = built.nawa(&[name]);
        assert!(!on_vm.status.success() && text(&on_vm.stderr).contains("use 'nawa build'"), "{name}");
    }

    let mistakes = include_str!("native/mistakes.txt").replace("\r\n", "\n");
    let wrong = built.scratch.join("wrong.nw");
    for case in mistakes.split("---\n") {
        let said = case.lines().next().unwrap().trim_start_matches("// ");
        std::fs::write(&wrong, case).unwrap();
        let (out, program) = built.program(wrong.to_str().unwrap());
        // Some are only found when the program runs
        let errors = if out.status.success() {
            let ran = Command::new(&program).output().unwrap();
            assert!(!ran.status.success(), "{case}");
            text(&ran.stderr)
        } else {
            text(&out.stderr)
        };
        assert!(errors.contains(said), "{case}\n{errors}");
    }
    // With "--check-memory": each must say this, when it runs
    let checked = include_str!("native/checked.txt").replace("\r\n", "\n");
    for case in checked.split("---\n") {
        let said = case.lines().next().unwrap().trim_start_matches("// ");
        std::fs::write(&wrong, case).unwrap();
        let program = built.scratch.join(format!("checked{}", std::env::consts::EXE_SUFFIX));
        let out = built.nawa(&["build", wrong.to_str().unwrap(), "--check-memory", "-o", program.to_str().unwrap()]);
        assert!(out.status.success(), "{case}\n{}", text(&out.stderr));
        let errors = text(&Command::new(&program).output().unwrap().stderr);
        assert!(errors.contains(said), "{case}\n{errors}");
    }
    // A C library that keeps a lent address: what NAWA still knows of that
    // memory keeps it from becoming a foreign slice
    let keeper = built.scratch.join("kept.o");
    let made = Command::new(clang()).args(["-c", "tests/native/kept.c", "-o"]).arg(&keeper)
        .current_dir(root).output().unwrap();
    assert!(made.status.success(), "{}", text(&made.stderr));
    let kept = include_str!("native/kept.txt").replace("\r\n", "\n");
    for case in kept.split("---\n") {
        let said = case.lines().next().unwrap().trim_start_matches("// ");
        std::fs::write(&wrong, case).unwrap();
        let program = built.scratch.join(format!("kept{}", std::env::consts::EXE_SUFFIX));
        let out = built.nawa(&["build", wrong.to_str().unwrap(), "--check-memory",
            "--link", keeper.to_str().unwrap(), "-o", program.to_str().unwrap()]);
        assert!(out.status.success(), "{case}\n{}", text(&out.stderr));
        let errors = text(&Command::new(&program).output().unwrap().stderr);
        assert!(errors.contains(said), "{case}\n{errors}");
    }
    // The programs above are clean: checking them changes nothing
    for name in ["tests/native/pointers", "tests/native/memory"] {
        let program = built.scratch.join(format!("clean{}", std::env::consts::EXE_SUFFIX));
        let out = built.nawa(&["build", &format!("{name}.nw"), "--check-memory", "-o", program.to_str().unwrap()]);
        assert!(out.status.success(), "{name}: {}", text(&out.stderr));
        let ran = Command::new(&program).output().unwrap();
        let wanted = std::fs::read_to_string(root.join(format!("{name}.expected"))).unwrap();
        assert_eq!(text(&ran.stdout), wanted.replace('\r', ""), "{name}");
        assert_eq!(text(&ran.stderr), "", "{name}");
    }
    // Pointers and slices are words, not objects: "values.nw" passes them through
    // every place that wants an object, then runs a hundred thousand rounds of
    // "at", "offset" and slicing
    let program = built.scratch.join(format!("values{}", std::env::consts::EXE_SUFFIX));
    let out = built.nawa(&["build", "tests/native/values.nw", "-o", program.to_str().unwrap()]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let wanted = std::fs::read_to_string(root.join("tests/native/values.expected")).unwrap().replace('\r', "");
    // Collecting before every allocation: a box that nothing holds would be found
    let ran = Command::new(&program).env("NAWA_GC_STRESS", "1").output().unwrap();
    assert_eq!(text(&ran.stdout), wanted, "{}", text(&ran.stderr));
    // Had the loop made one object a round there would be over a hundred thousand
    let ran = Command::new(&program).env("NAWA_GC_STATS", "2").output().unwrap();
    let report = text(&ran.stderr);
    let made: usize = report.lines()
        .find_map(|line| line.strip_prefix("gc: ")?.strip_suffix(" objects made")?.parse().ok())
        .unwrap_or_else(|| panic!("{report}"));
    assert!(made < 1000, "{report}");

    // One part for each place where an object is made of a pointer or a slice
    let program = built.scratch.join(format!("roots{}", std::env::consts::EXE_SUFFIX));
    let out = built.nawa(&["build", "tests/native/roots.nw", "-o", program.to_str().unwrap()]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let wanted = std::fs::read_to_string(root.join("tests/native/roots.expected")).unwrap().replace('\r', "");
    let ran = Command::new(&program).env("NAWA_GC_STRESS", "1").output().unwrap();
    assert_eq!(text(&ran.stdout), wanted, "{}", text(&ran.stderr));

    // "nawac" links as "nawa build" does
    let nawac = built.scratch.join(format!("nawac{}", std::env::consts::EXE_SUFFIX));
    let made = built.nawa(&["--legacy-front", "build", "selfhost/nawac.nw", "-o", nawac.to_str().unwrap()]);
    assert!(made.status.success(), "{}", text(&made.stderr));
    let home = built.scratch.join("home");
    let made = built.nawa(&["setup", home.to_str().unwrap()]);
    assert!(made.status.success(), "{}", text(&made.stderr));
    let program = built.scratch.join(format!("by-nawac{}", std::env::consts::EXE_SUFFIX));
    let out = Command::new(&nawac)
        .arg("--link").arg(built.scratch.join("ffi.o"))
        .arg(root.join("tests/native/ffi.nw")).arg("-o").arg(&program)
        .env("NAWA_HOME", &home)
        .output().unwrap();
    assert!(out.status.success(), "{}", text(&out.stderr));
    let ran = Command::new(&program).output().unwrap();
    let wanted = std::fs::read_to_string(root.join("tests/native/ffi.expected")).unwrap();
    assert_eq!(text(&ran.stdout), wanted.replace('\r', ""));
    let _ = std::fs::remove_dir_all(&built.scratch);
}
