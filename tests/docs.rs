// Documentation comments and their metadata (selfhost/docs.nw, NDCM): what is
// extracted, that line endings do not change it, and that the comments change
// nothing in the program. Needs clang for the built program
// (NAWA_REQUIRE_CLANG makes its absence a failure).
use std::path::PathBuf;
use std::process::{Command, Output};

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace('\r', "")
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn scratch(name: &str) -> PathBuf {
    let made = std::env::temp_dir().join(format!("nawa-docs-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&made).unwrap();
    made
}

// The extractor, run from the root so that "file" is the same everywhere
fn extract(words: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nawa"))
        .args(["--legacy-front", "selfhost/docs.nw"]).args(words).current_dir(root())
        .env("NAWA_LIBRARY", root().join("lib/Nawa"))
        .output().unwrap()
}

fn extracted(words: &[&str]) -> String {
    let out = extract(words);
    assert!(out.status.success(), "{}", text(&out.stderr));
    text(&out.stdout)
}

// A fixture as it is checked out, with "\n" whatever git made of it
fn fixture(name: &str) -> String {
    std::fs::read_to_string(root().join("tests/docs").join(name)).unwrap().replace('\r', "")
}

// The JSON without the file's name and the byte offsets, which line endings and
// the folder change
fn without_offsets(json: &str) -> String {
    let body = &json[json.find("\"declarations\"").unwrap()..];
    let mut parts = body.split("\"byte\":");
    let mut made = parts.next().unwrap().to_string();
    for part in parts {
        made.push_str(part.trim_start_matches(|c: char| c.is_ascii_digit()));
    }
    made
}

#[test]
fn the_metadata_is_what_is_expected() {
    let folder = scratch("golden");
    for name in ["forms", "edges"] {
        // With "\n" lines the output is the file beside the fixture, byte offsets too
        let source = folder.join(format!("{name}.nw"));
        std::fs::write(&source, fixture(&format!("{name}.nw"))).unwrap();
        let said = extracted(&["--validate", source.to_str().unwrap()]);
        let wanted = fixture(&format!("{name}.json"));
        let body = |json: &str| json[json.find("\"declarations\"").unwrap()..].to_string();
        assert_eq!(body(&said), body(&wanted), "{name}");
        // With "\r\n" only the offsets differ
        std::fs::write(&source, fixture(&format!("{name}.nw")).replace('\n', "\r\n")).unwrap();
        let windows = extracted(&["--validate", source.to_str().unwrap()]);
        assert_eq!(without_offsets(&windows), without_offsets(&said), "{name} with CRLF");
    }
    // Warnings only when asked for
    let plain = extracted(&["tests/docs/edges.nw"]);
    assert!(!plain.contains("\"warnings\""), "{plain}");
    assert!(plain.starts_with("{\"format\":\"nawa-doc-metadata\",\"version\":1,"), "{plain}");

    // An unterminated block is the error it always was
    let broken = folder.join("broken.nw");
    std::fs::write(&broken, "/** never closed\nfunction f() end\n").unwrap();
    let out = extract(&[broken.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    assert!(text(&out.stderr).contains(":1:1: unterminated block comment"), "{}", text(&out.stderr));
    let _ = std::fs::remove_dir_all(&folder);
}

// The same program with and without its documentation: the same output on the
// VM and built, and the same NIR. Both front ends accept it
#[test]
fn documentation_changes_nothing_in_a_program() {
    let folder = scratch("program");
    let documented = fixture("program.nw");
    // Ordinary comments in the same places, so lines and columns stay
    let plain: String = documented.lines().map(|line| {
        let code = line.trim_start();
        let margin = &line[..line.len() - code.len()];
        if let Some(rest) = code.strip_prefix("///") {
            format!("{margin}// {rest}\n")
        } else if let Some(rest) = code.strip_prefix("/**") {
            format!("{margin}/* {rest}\n")
        } else {
            format!("{line}\n")
        }
    }).collect();
    let front = folder.join(format!("nawa-front{}", std::env::consts::EXE_SUFFIX));
    let clang = std::env::var("NAWA_CLANG").unwrap_or_else(|_| "clang".into());
    let native = Command::new(&clang).arg("--version").output().is_ok();
    assert!(native || std::env::var_os("NAWA_REQUIRE_CLANG").is_none(), "clang is needed");
    if native {
        let built = Command::new(env!("CARGO_BIN_EXE_nawa"))
            .args(["--legacy-front", "build", "selfhost/module.nw", "-o"]).arg(&front)
            .current_dir(root()).output().unwrap();
        assert!(built.status.success(), "{}", text(&built.stderr));
    }
    let mut results = Vec::new();
    for (name, source) in [("documented", &documented), ("plain", &plain)] {
        let here = folder.join(name);
        std::fs::create_dir_all(&here).unwrap();
        std::fs::write(here.join("p.nw"), source).unwrap();
        let nawa = |words: &[&str], legacy: bool| {
            let mut command = Command::new(env!("CARGO_BIN_EXE_nawa"));
            if legacy {
                command.arg("--legacy-front");
            }
            let out = command.args(words).current_dir(&here)
                .env("NAWA_FRONT", &front).env("NAWA_LIBRARY", root().join("lib/Nawa"))
                .output().unwrap();
            assert!(out.status.success(), "{name} {words:?}: {}", text(&out.stderr));
            text(&out.stdout)
        };
        let mut said = vec![nawa(&["p.nw"], true)];
        if native {
            said.push(nawa(&["p.nw"], false));
            said.push(nawa(&["ir", "p.nw"], false));
            nawa(&["build", "p.nw", "-o", &format!("p{}", std::env::consts::EXE_SUFFIX)], false);
            let run = Command::new(here.join(format!("p{}", std::env::consts::EXE_SUFFIX))).output().unwrap();
            assert!(run.status.success(), "{}", text(&run.stderr));
            said.push(text(&run.stdout));
            assert_eq!(said[0], said[1], "the two front ends");
            assert_eq!(said[0], said[3], "VM and built");
        }
        assert_eq!(said[0], "5\n/** not a doc */ /// nor this\n4\n", "{name}");
        results.push(said);
    }
    assert_eq!(results[0], results[1]);
    let _ = std::fs::remove_dir_all(&folder);
}
