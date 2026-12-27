// A built program must do what the VM does. Without clang these are skipped;
// CI sets NAWA_REQUIRE_CLANG so that they cannot be skipped there.
use super::{emit, link};
use crate::{lexer::Lexer, parser::Parser};
use std::process::Command;

fn tree(source: &str) -> crate::ast::Program {
    let tokens = Lexer::new(source).tokenize().unwrap();
    Parser::new(tokens).parse_program().unwrap()
}

fn ir(source: &str) -> Result<String, String> {
    let (module, entry) = crate::compiler::nir_program(&tree(source))?;
    emit(&module, entry)
}

fn have_clang() -> bool {
    let found = Command::new(link::clang()).arg("--version").output().is_ok();
    assert!(found || std::env::var_os("NAWA_REQUIRE_CLANG").is_none(), "clang is required");
    if !found {
        eprintln!("skipped: no clang");
    }
    found
}

#[test]
fn an_empty_main_builds_and_runs() {
    let text = ir("function main() as Void end").unwrap();
    assert!(text.contains("define i32 @main()"), "{text}");
    if !have_clang() {
        return;
    }
    let name = if cfg!(windows) { "empty.exe" } else { "empty" };
    let program = std::env::temp_dir().join(format!("nawa-test-{}-{name}", std::process::id()));
    link::program(&text, &program).unwrap();
    let ran = Command::new(&program).output().unwrap();
    let _ = std::fs::remove_file(&program);
    assert!(ran.status.success() && ran.stdout.is_empty() && ran.stderr.is_empty());
}

#[test]
fn what_is_not_built_yet_is_refused_with_its_line() {
    let error = ir("import Nawa.IO;\nfunction main() as Void\n  echo! 1;\nend").unwrap_err();
    assert!(error.starts_with("line 3: not supported by 'nawa build' yet"), "{error}");
}
