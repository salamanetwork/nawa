// The base every change is tested against: tests/all_features/main.nw uses
// every feature of the language, and failures/ holds the ways a program stops
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/all_features")
}

// An empty folder to run in, so that nothing is left in the repository
fn scratch(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("nawa-all-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn run(program: &Path, args: &[&str], at: &Path, typed: &str) -> Output {
    let mut child = Command::new(program)
        .args(args)
        .current_dir(at)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // A program that reads nothing may be gone already
    let _ = child.stdin.take().unwrap().write_all(typed.as_bytes());
    child.wait_with_output().unwrap()
}

fn nawa(args: &[&str], at: &Path, typed: &str) -> Output {
    run(Path::new(env!("CARGO_BIN_EXE_nawa")), args, at, typed)
}

// Git on Windows may have given the files CRLF line ends
fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace("\r\n", "\n")
}

fn read(path: &Path) -> String {
    text(&fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())))
}

fn files(at: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(at).unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().map_or(false, |e| e == "nw"))
        .collect();
    found.sort();
    found
}

#[test]
fn every_feature_gives_the_expected_output() {
    let at = scratch("run");
    let main = folder().join("main.nw");
    let ran = nawa(&[main.to_str().unwrap(), "one", "two"], &at, "typed line\n");
    assert_eq!(text(&ran.stderr), "");
    let (printed, expected) = (text(&ran.stdout), read(&folder().join("expected.txt")));
    for (number, (got, wanted)) in printed.lines().zip(expected.lines()).enumerate() {
        assert_eq!(got, wanted, "line {} of expected.txt", number + 1);
    }
    assert_eq!(printed, expected);
    let _ = fs::remove_dir_all(at);
}

#[test]
fn its_test_blocks_pass() {
    let ran = nawa(&["test", "main.nw"], &folder(), "");
    let printed = text(&ran.stdout);
    assert!(ran.status.success() && printed.ends_with("2 passed, 0 failed\n"), "{printed}");
}

#[test]
fn every_failure_is_reported_as_expected() {
    let at = folder().join("failures");
    for path in files(&at) {
        let name = path.file_name().unwrap().to_str().unwrap();
        let ran = nawa(&[name], &at, "");
        assert_eq!(text(&ran.stdout), read(&path.with_extension("out")), "{name}");
        assert_eq!(text(&ran.stderr), read(&path.with_extension("err")), "{name}");
        assert_eq!(ran.status.code(), Some(1), "{name}");
    }
}

// An error inside a task ends a built program too, on the task's own stack
#[test]
fn a_failing_task_builds_and_fails_the_same() {
    let at = scratch("task-failures");
    let ending = if cfg!(windows) { ".exe" } else { "" };
    for name in ["task", "deadlock"] {
        let file = format!("{name}.nw");
        fs::write(at.join(&file), read(&folder().join("failures").join(&file))).unwrap();
        let program = at.join(format!("{name}{ending}"));
        let built = nawa(&["build", &file, "-o", program.to_str().unwrap()], &at, "");
        let said = text(&built.stderr);
        if said.contains("cannot run 'clang'") && std::env::var_os("NAWA_REQUIRE_CLANG").is_none() {
            break;
        }
        assert!(built.status.success(), "{name}: {said}");
        let vm = nawa(&[&file], &at, "");
        let own = run(&program, &[], &at, "");
        assert_eq!(text(&own.stdout), text(&vm.stdout), "{name}");
        assert_eq!(text(&own.stderr), text(&vm.stderr), "{name}");
        assert_eq!(own.status.code(), Some(1), "{name}");
    }
    let _ = fs::remove_dir_all(at);
}

// Each section builds and behaves as in the VM
#[test]
fn nawa_build_matches_the_vm_in_each_section() {
    let at = scratch("build");
    fs::create_dir_all(at.join("features")).unwrap();
    let ending = if cfg!(windows) { ".exe" } else { "" };
    for path in files(&folder().join("features")) {
        let section = path.file_stem().unwrap().to_str().unwrap().to_string();
        fs::write(at.join("features").join(format!("{section}.nw")), read(&path)).unwrap();
    }
    for path in files(&folder().join("features")) {
        let section = path.file_stem().unwrap().to_str().unwrap().to_string();
        let source = read(&path);
        // The section's own function is the one named "...Section"
        let call = source.lines()
            .find_map(|l| l.strip_prefix("function ").filter(|l| l.contains("Section(")))
            .and_then(|l| l.split('(').next())
            .unwrap_or_else(|| panic!("{section} has no '...Section' function"));
        // What the sections use of each other
        let others = match section.as_str() {
            "AnyValues" => "import features.Objects;\n",
            _ => "",
        };
        // Only the one that needs the arguments asks for them
        let (params, args) = match section.as_str() {
            "System" => ("args as Array of String", "args"),
            _ => ("", ""),
        };
        fs::write(at.join("one.nw"), format!(
            "import features.{section};\n{others}\nfunction main({params}) as Void\n    {call}({args});\nend\n",
        )).unwrap();
        let program = at.join(format!("{section}{ending}"));
        let built = nawa(&["build", "one.nw", "-o", program.to_str().unwrap()], &at, "");
        let said = text(&built.stderr);
        if said.contains("cannot run 'clang'") && std::env::var_os("NAWA_REQUIRE_CLANG").is_none() {
            continue;
        }
        assert!(built.status.success(), "{section}: {said}");
        let vm = nawa(&["one.nw"], &at, "typed line\n");
        let own = run(&program, &[], &at, "typed line\n");
        assert_eq!(text(&own.stdout), text(&vm.stdout), "{section}");
        assert_eq!(text(&own.stderr), text(&vm.stderr), "{section}");
        assert_eq!(own.status.code(), vm.status.code(), "{section}");
    }
    let _ = fs::remove_dir_all(at);
}

// Millions of values come and go: what the program computes is what the VM
// computes, and what it keeps in memory stays small
#[test]
fn the_collector_keeps_a_busy_program_small() {
    let at = scratch("gc");
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/gc_stress.nw");
    fs::write(at.join("gc.nw"), read(&source)).unwrap();
    let program = at.join(if cfg!(windows) { "gc.exe" } else { "gc" });
    let built = nawa(&["build", "gc.nw", "-o", program.to_str().unwrap()], &at, "");
    let said = text(&built.stderr);
    if said.contains("cannot run 'clang'") && std::env::var_os("NAWA_REQUIRE_CLANG").is_none() {
        return;
    }
    assert!(built.status.success(), "{said}");
    let vm = nawa(&["gc.nw"], &at, "");
    let own = Command::new(&program).env("NAWA_GC_STATS", "1").output().unwrap();
    assert_eq!(text(&own.stdout), text(&vm.stdout));
    assert!(own.status.success());
    // "gc: N collections, M objects left, peak K KB"
    let report = text(&own.stderr);
    let numbers: Vec<usize> = report.split(|c: char| !c.is_ascii_digit())
        .filter_map(|n| n.parse().ok())
        .collect();
    let [collections, _, peak] = numbers[..] else {
        panic!("{report}");
    };
    // Without collecting it would take hundreds of megabytes
    assert!(collections > 10 && peak < 64 * 1024, "{report}");
    let _ = fs::remove_dir_all(at);
}

// Garbage must be collected when "Memory.limit" is met, whatever the threshold
#[test]
fn a_memory_limit_collects_before_it_fails() {
    let at = scratch("pressure");
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/gc_pressure.nw");
    fs::write(at.join("p.nw"), read(&source)).unwrap();
    let vm = nawa(&["p.nw"], &at, "");
    assert!(vm.status.success(), "{}", text(&vm.stderr));
    assert_eq!(text(&vm.stdout), "1506872\n999999\n");
    let program = at.join(if cfg!(windows) { "p.exe" } else { "p" });
    let built = nawa(&["build", "p.nw", "-o", program.to_str().unwrap()], &at, "");
    let said = text(&built.stderr);
    if said.contains("cannot run 'clang'") && std::env::var_os("NAWA_REQUIRE_CLANG").is_none() {
        return;
    }
    assert!(built.status.success(), "{said}");
    let own = Command::new(&program).output().unwrap();
    assert_eq!(text(&own.stdout), "1506872\n999999\n", "{}", text(&own.stderr));
    let _ = fs::remove_dir_all(at);
}

#[test]
fn the_whole_program_builds_and_gives_the_expected_output() {
    let at = scratch("whole");
    let program = at.join(if cfg!(windows) { "all.exe" } else { "all" });
    let main = folder().join("main.nw");
    let built = nawa(
        &["build", main.to_str().unwrap(), "-o", program.to_str().unwrap()],
        &at,
        "",
    );
    let said = text(&built.stderr);
    if said.contains("cannot run 'clang'") && std::env::var_os("NAWA_REQUIRE_CLANG").is_none() {
        return;
    }
    assert!(built.status.success(), "{said}");
    let ran = run(&program, &["one", "two"], &at, "typed line\n");
    assert_eq!(text(&ran.stderr), "");
    assert_eq!(text(&ran.stdout), read(&folder().join("expected.txt")));
    let _ = fs::remove_dir_all(at);
}

// Every failure is reported by the built program as by the VM
#[test]
fn every_failure_is_the_same_when_built() {
    let at = folder().join("failures");
    let out = scratch("failures");
    for path in files(&at) {
        let name = path.file_name().unwrap().to_str().unwrap();
        let program = out.join(if cfg!(windows) { "f.exe" } else { "f" });
        let built = nawa(&["build", name, "-o", program.to_str().unwrap()], &at, "");
        let said = text(&built.stderr);
        if said.contains("cannot run 'clang'") && std::env::var_os("NAWA_REQUIRE_CLANG").is_none() {
            return;
        }
        assert!(built.status.success(), "{name}: {said}");
        let ran = run(&program, &[], &at, "");
        assert_eq!(text(&ran.stdout), read(&path.with_extension("out")), "{name}");
        assert_eq!(text(&ran.stderr), read(&path.with_extension("err")), "{name}");
        assert_eq!(ran.status.code(), Some(1), "{name}");
    }
    let _ = fs::remove_dir_all(out);
}

// Fails when the language gains a keyword or a built-in that no section uses
#[test]
fn nothing_in_the_language_is_left_out() {
    let mut program = read(&folder().join("main.nw"));
    for path in files(&folder().join("features")).into_iter()
        .chain(files(&folder().join("failures")))
    {
        program.push_str(&read(&path));
    }
    // Comments do not count
    let code: String = program.lines()
        .map(|l| l.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n");
    let words: std::collections::HashSet<&str> =
        code.split(|c: char| !c.is_alphanumeric() && c != '_').collect();
    let source = |name: &str| read(&Path::new(env!("CARGO_MANIFEST_DIR")).join(name));
    let mut missing = Vec::new();

    let tokens = source("src/token.rs");
    let table = tokens.split("keywords! {").nth(1).unwrap().split('}').next().unwrap();
    // Kept for later versions: they mean nothing yet
    let reserved = ["package", "default", "async", "await"];
    for keyword in table.split('"').skip(1).step_by(2) {
        if !reserved.contains(&keyword) && !words.contains(keyword) {
            missing.push(keyword.to_string());
        }
    }
    for line in source("src/builtins.rs").lines().map(str::trim) {
        // ("String", "trim") => Trim,
        let Some((pattern, _)) = line.split_once(") => ") else {
            continue;
        };
        if let (true, Some(mut name)) = (pattern.starts_with("(\""), pattern.rsplit('"').nth(1)) {
            if pattern.starts_with("(\"Process\"") {
                name = "run"; // "start" is private: "Process.run" is how it is reached
            }
            // "Task" and "Channel" are how these are reached
            if pattern.starts_with("(\"Scheduler\"") && name != "pause" {
                continue;
            }
            // What rectangular arrays are written with, in the front end in
            // Nawa only: tests/newfront/grid.nw uses it
            if name == "requireInside" {
                continue;
            }
            // What "OwnedBuffer" is written with, and the count of live ones:
            // the front end in Nawa only, tests/newfront/owned.nw uses them
            if pattern.starts_with("(\"owned memory\"") || pattern.starts_with("(\"Memory\", \"owned\"") {
                continue;
            }
            if !code.contains(&format!(".{name}(")) {
                missing.push(format!(".{name}()"));
            }
        }
    }
    // The methods of the library classes written in Nawa
    for library in ["lib/Nawa/Set.nw", "lib/Nawa/Text.nw"] {
        for line in source(library).lines().map(str::trim) {
            if let Some(name) = line.strip_prefix("function ").and_then(|l| l.split('(').next()) {
                if !code.contains(&format!(".{name}(")) {
                    missing.push(format!("{library}: {name}"));
                }
            }
        }
    }
    let limits = source("src/limits.rs");
    let table = limits.split("const ALL").nth(1).unwrap().split("];").next().unwrap();
    for name in table.split('"').skip(1).step_by(2) {
        if !words.contains(name) {
            missing.push(name.to_string());
        }
    }
    assert!(missing.is_empty(), "add these to tests/all_features: {missing:?}");
}

#[test]
fn a_mistake_in_an_imported_file_is_shown_there() {
    let at = scratch("module");
    fs::write(at.join("Mod.nw"), "function bad() as Void\n  var = 1;\nend\n").unwrap();
    fs::write(at.join("main.nw"), "import Mod;\nfunction main() as Void\nend\n").unwrap();
    let said = text(&nawa(&["main.nw"], &at, "").stderr);
    assert!(said.starts_with("Mod.nw:2:7: error: expected a name\n"), "{said}");
    let _ = fs::remove_dir_all(at);
}

// examples/everything.nw is the one long example to try by hand: it has to stay
// right in the VM and when built
#[test]
fn the_long_example_runs_and_builds() {
    let at = scratch("everything");
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
    let main = examples.join("everything.nw");
    let expected = read(&examples.join("everything.expected.txt"));
    let ran = nawa(&[main.to_str().unwrap()], &at, "");
    assert_eq!(text(&ran.stderr), "");
    assert_eq!(text(&ran.stdout), expected);
    let tested = nawa(&["test", main.to_str().unwrap()], &at, "");
    assert!(tested.status.success(), "{}", text(&tested.stdout));
    let program = at.join(if cfg!(windows) { "every.exe" } else { "every" });
    let built = nawa(&["build", main.to_str().unwrap(), "-o", program.to_str().unwrap()], &at, "");
    let said = text(&built.stderr);
    if said.contains("cannot run 'clang'") && std::env::var_os("NAWA_REQUIRE_CLANG").is_none() {
        return;
    }
    assert!(built.status.success(), "{said}");
    let own = run(&program, &[], &at, "");
    assert_eq!(text(&own.stderr), "");
    assert_eq!(text(&own.stdout), expected);
    let _ = fs::remove_dir_all(at);
}
