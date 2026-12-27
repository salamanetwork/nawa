// A built program must do what the VM does. Without clang these are skipped;
// CI sets NAWA_REQUIRE_CLANG so that they cannot be skipped there.
use super::{emit, link};
use crate::loader::SourceFile;
use std::process::Command;

const IMPORTS: &str = "import Nawa.IO;\nimport Nawa.Types.*;\n";

fn load(source: &str) -> (crate::ast::Program, Vec<SourceFile>) {
    let read = |name: &str| Err::<SourceFile, String>(format!("no file {name}"));
    let mut files = Vec::new();
    let tree = crate::loader::load("t.nw", source, &read, &mut files).unwrap();
    (tree, files)
}

fn ir(source: &str) -> Result<(String, Vec<SourceFile>), String> {
    let (tree, files) = load(source);
    let (module, entry) = crate::compiler::nir_program(&tree)?;
    Ok((emit(&module, entry, &files)?, files))
}

fn have_clang() -> bool {
    let found = Command::new(link::clang()).arg("--version").output().is_ok();
    assert!(found || std::env::var_os("NAWA_REQUIRE_CLANG").is_none(), "clang is required");
    if !found {
        eprintln!("skipped: no clang");
    }
    found
}

// What "nawa t.nw" prints, and the report if it fails
fn in_vm(source: &str, files: &[SourceFile]) -> (String, String) {
    let (tree, _) = load(source);
    let code = crate::compiler::compile(&tree).unwrap();
    let mut out = Vec::new();
    let result = crate::vm::run(&code, &[], &mut "".as_bytes(), &mut out);
    let report = result.err().map(|e| crate::diagnostics::render("t.nw", files, &e));
    (String::from_utf8(out).unwrap(), report.unwrap_or_default())
}

// Builds "main" with this body and compares it with the VM
fn same(name: &str, body: &str) {
    let source = format!("{IMPORTS}function main() as Void\n{body}\nend\n");
    let (text, files) = ir(&source).unwrap_or_else(|e| panic!("{name}: {e}"));
    let (printed, report) = in_vm(&source, &files);
    if !have_clang() {
        return;
    }
    let ending = if cfg!(windows) { ".exe" } else { "" };
    let program = std::env::temp_dir()
        .join(format!("nawa-test-{}-{name}{ending}", std::process::id()));
    link::program(&text, &program).unwrap();
    let ran = Command::new(&program).output().unwrap();
    let _ = std::fs::remove_file(&program);
    assert_eq!(String::from_utf8_lossy(&ran.stdout), printed, "{name}");
    assert_eq!(String::from_utf8_lossy(&ran.stderr), report, "{name}");
    assert_eq!(ran.status.code(), Some(i32::from(!report.is_empty())), "{name}");
}

#[test]
fn an_empty_main_builds_and_runs() {
    same("empty", "");
}

#[test]
fn numbers_print_as_in_the_vm() {
    same("numbers", r#"
  var a as Int = 40;
  var f as Float = 1.5;
  var u as UnsignedInteger64 = 10;
  var b as Bool = a > 3;
  a += 2;
  echo! a * 3 - a / 5 % 3;
  echo! f * Float(a) - 0.1;
  echo! u + a;
  echo! u > a;
  echo! u * u ** 3;
  echo! -a;
  echo! not b;
  echo! "done: \"quoted\" \\ عربي";
  echo! a ** 2;
  echo! (a & 6) | (a << 2) ^ 1;
  echo! ~a >> 1;
  echo! Float(a) / 0.0;
  echo! -Float(a) / 0.0;
  echo! 0.0 / 0.0 == 0.0 / 0.0;
  echo! 2.0 ** 0.5;
  echo! 7.5 % 2.0;
  echo! 100000000000000000000.0 * 10.0;
  echo! 0.00000001;
  echo! Int(f * -3.0);
  echo! Int(u);
  echo! Float(u);
  echo! -7 / 2;
  echo! -7 % 2;
  echo! u - 10;
  echo! 9223372036854775807;"#);
}

#[test]
fn errors_are_reported_as_by_the_vm() {
    let big = "var a = 9223372036854775807;\n  var low = -a - 1;";
    let cases = [
        ("add", "echo! a + 1;"),
        ("sub", "echo! low - 1;"),
        ("mul", "echo! a * 2;"),
        ("neg", "echo! -low;"),
        ("div", "echo! a / 0;"),
        ("rem", "echo! a % 0;"),
        ("divlow", "echo! low / -1;"),
        ("remlow", "echo! low % -1;"),
        ("pow", "echo! a ** 2;"),
        ("negpow", "echo! 2 ** -1;"),
        ("shl", "echo! 1 << 64;"),
        ("shr", "echo! 1 >> -1;"),
        ("toint", "echo! Int(100000000000000000000.0);"),
        ("usub", "var u as UnsignedInteger64 = 1;\n  echo! u - 2;"),
        ("udiv", "var u as UnsignedInteger64 = 1;\n  echo! u / 0;"),
        ("ufit", "var u as UnsignedInteger64 = -a;"),
        ("novalue", "var x as Int;\n  echo! x;"),
    ];
    for (name, body) in cases {
        same(name, &format!("  echo! \"before\";\n  {big}\n  {body}\n  echo! \"after\";"));
    }
}

#[test]
fn what_is_not_built_yet_is_refused_with_its_line() {
    let source = "import Nawa.IO;\nfunction main() as Void\n  var s = \"a\";\nend";
    let error = ir(source).unwrap_err();
    assert!(error.starts_with("line 3: not supported by 'nawa build' yet: String"), "{error}");
}
