// "private" at the top of a file: the name is of that file only, and what a
// file offers may not mention its private types. The front end written in Nawa
// checks it, so these tests need clang to build that front end
// (NAWA_REQUIRE_CLANG makes its absence a failure). The legacy front end says
// that it cannot, which needs nothing.
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace('\r', "")
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn nawa(words: &[&str], front: Option<&Path>, here: &Path) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_nawa"));
    match front {
        Some(front) => command.env("NAWA_FRONT", front).args(words),
        None => command.arg("--legacy-front").args(words),
    };
    command.current_dir(here).env("NAWA_LIBRARY", root().join("lib/Nawa")).output().unwrap()
}

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("nawa-private-{name}-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("lib")).unwrap();
    folder
}

// The front end written in Nawa, built once for a test
fn front(folder: &Path) -> Option<PathBuf> {
    let clang = std::env::var("NAWA_CLANG").unwrap_or_else(|_| "clang".into());
    if Command::new(clang).arg("--version").output().is_err() {
        assert!(std::env::var_os("NAWA_REQUIRE_CLANG").is_none(), "clang is required but is not there");
        eprintln!("skipped: no clang");
        return None;
    }
    let made = folder.join(if cfg!(windows) { "front.exe" } else { "front" });
    let built = nawa(&["build", "selfhost/module.nw", "-o", made.to_str().unwrap()], None, &root());
    assert!(built.status.success(), "{}", text(&built.stderr));
    Some(made)
}

const HIDDEN: &str = "private const SECRET = 1;
private function help() as Int return SECRET; end
private class Node public static function make() as Int return 1; end end end
private interface Marked function mark() as Int; end
private record Pair(a as Int);
private enum Color define Red; define Green; end
private type Count = Int;
private class Box of T end
function open_() as Int return help(); end
";

// A line of the main file, which imports lib.hidden, and the private name it uses
const REFUSED: [(&str, &str); 22] = [
    ("function main() as Void echo! help(); end", "help"),
    ("function main() as Void echo! SECRET; end", "SECRET"),
    ("function main() as Void var f = help; end", "help"),
    ("function main() as Void var n = new Node(); end", "Node"),
    ("function main() as Void echo! Node.make(); end", "Node"),
    ("function f(x as Node) as Void end", "Node"),
    ("function f(x as Array of Node?) as Void end", "Node"),
    ("class C inherits Node end", "Node"),
    ("class C implements Marked public function mark() as Int return 1; end end end", "Marked"),
    ("function f() as Int var p = new Pair(1); return p.a; end", "Pair"),
    ("function f() as Void echo! Color.Red; end", "Color"),
    ("function f() as Void var c as Count = 1; end", "Count"),
    ("function f() as Void var b = new Box of Int(); end", "Box"),
    ("function f(x as Any) as Bool return x is Node; end", "Node"),
    ("function f() as Void var g = function(x as Int) as Int => help() + x; end", "help"),
    ("function main() as Void echo! \"${help()}\"; end", "help"),
    ("function main() as Void echo! lib.hidden.help(); end", "help"),
    ("function f(x as lib.hidden.Node) as Void end", "Node"),
    ("test \"x\" assert help() == 1; end", "help"),
    ("extend Node function f() as Int return 1; end end", "Node"),
    ("function f() as Void throws Node end", "Node"),
    ("function f of T as Node(x as T) as Void end", "Node"),
];

// The same through "import lib.hidden as h;"
const THROUGH_AS: [(&str, &str); 5] = [
    ("function main() as Void echo! h.help(); end", "help"),
    ("function main() as Void echo! h.SECRET; end", "SECRET"),
    ("function f(x as h.Node) as Void end", "Node"),
    ("function main() as Void var n = new h.Node(); end", "Node"),
    ("function main() as Void echo! help(); end", "help"),
];

const H: &str = "private class H public var n as Int = 0; end end ";
const I: &str = "private interface I function f() as Int; end ";

// A file of a module, and what is said about it
fn signatures() -> Vec<(String, &'static str)> {
    let with = |rest: &str| format!("{H}{rest}");
    let faced = |rest: &str| format!("{I}{rest}");
    vec![
        (with("function f(x as H) as Void end"), "public function 'f' exposes the private type 'H'"),
        (with("function f() as H return new H(); end"), "public function 'f' exposes"),
        (with("function f() as Array of H return []; end"), "public function 'f' exposes"),
        (with("function f() as Map of (String, H?) return [:]; end"), "public function 'f' exposes"),
        (with("function f(g as function(H) as Int) as Void end"), "public function 'f' exposes"),
        (with("function f of T as H(x as T) as Void end"), "public function 'f' exposes"),
        (with("class P public var h as H = new H(); end end"), "public field 'P.h' exposes"),
        (with("class P protected var h as H? = null; end end"), "public field 'P.h' exposes"),
        (with("record R(h as H);"), "public field 'R.h' exposes"),
        (with("class P public property h as H? = null; end end"), "public property 'P.h' exposes"),
        (with("class P public function get() as H return new H(); end end end"), "public method 'P.get' exposes"),
        (with("class P public function P(h as H) as Self end end end"), "public method 'P.P' exposes"),
        (with("class P inherits H end"), "public class 'P' exposes the private type 'H'"),
        (faced("class P implements I public function f() as Int return 1; end end end"), "public class 'P' exposes the private type 'I'"),
        (faced("interface J inherits I end"), "public interface 'J' exposes"),
        (with("interface J function f() as H; end"), "method 'f' of public interface 'J' exposes"),
        (with("type Open = H;"), "public type 'Open' exposes"),
        (with("enum E define One(h as H); end"), "public field 'E.One.h' exposes"),
        ("private class Oops inherits Error public function Oops() as Self super(\"x\"); end end end function f() as Void throws Oops throw new Oops(); end".into(),
         "public function 'f' exposes the private type 'Oops'"),
        (with("function f(x) end"), "parameter 'x' of public function 'f' needs its type written"),
        ("private macro m!() end".into(), "'private' is for a function"),
        ("private test \"t\" end".into(), "'private' is for a function"),
        ("private extend Int function f() as Int return 1; end end".into(), "'private' is for a function"),
        ("private external function abs(x as Int32) as Int32;".into(), "cannot be 'private'"),
        ("private function main() as Void end".into(), "'main' cannot be 'private'"),
    ]
}

#[test]
fn a_private_name_is_of_its_file_only() {
    let folder = scratch("all");
    let Some(front) = front(&folder) else { return };
    // What is allowed, on the VM and built, and the module's own tests
    for name in ["ok", "two"] {
        let here = root().join(format!("tests/private/{name}"));
        let wanted = std::fs::read_to_string(here.join("main.expected")).unwrap().replace('\r', "");
        let ran = nawa(&["main.nw"], Some(&front), &here);
        assert_eq!(text(&ran.stdout), wanted, "VM, {name}: {}", text(&ran.stderr));
        let program = folder.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
        let built = nawa(&["build", "main.nw", "-o", program.to_str().unwrap()], Some(&front), &here);
        assert!(built.status.success(), "{name}: {}", text(&built.stderr));
        let ran = Command::new(&program).env("NAWA_GC_STRESS", "1").output().unwrap();
        assert_eq!(text(&ran.stdout), wanted, "built, {name}: {}", text(&ran.stderr));
    }
    let tested = nawa(&["test", "shapes.nw"], Some(&front), &root().join("tests/private/ok"));
    assert!(text(&tested.stdout).contains("1 passed"), "{}", text(&tested.stdout));
    // What is refused
    let run_with = |module: &str, source: &str| {
        std::fs::write(folder.join("lib").join(format!("{module}.nw")), source).unwrap();
        let ran = nawa(&["main.nw"], Some(&front), &folder);
        assert!(!ran.status.success(), "accepted: {source}");
        text(&ran.stderr)
    };
    for (import, cases) in [("import lib.hidden;", &REFUSED[..]), ("import lib.hidden as h;", &THROUGH_AS[..])] {
        for (line, name) in cases {
            std::fs::write(folder.join("main.nw"), format!("{import}\n{line}\n")).unwrap();
            let said = run_with("hidden", HIDDEN);
            let wanted = format!("main.nw:2:1: error: '{name}' is private to module 'lib.hidden'");
            assert!(said.contains(&wanted), "{line}: {said}");
        }
    }
    std::fs::write(folder.join("main.nw"), "import lib.sig;\nfunction main() as Void end\n").unwrap();
    for (source, wanted) in signatures() {
        let said = run_with("sig", &source);
        assert!(said.contains(wanted), "{source}: {said}");
    }
    let _ = std::fs::remove_dir_all(&folder);
}

// It does not check who may name what, so it must not take the word
#[test]
fn the_legacy_front_end_refuses_private() {
    let folder = scratch("legacy");
    std::fs::write(folder.join("main.nw"), "private function f() as Int return 1; end\necho! f();\n").unwrap();
    let ran = nawa(&["main.nw"], None, &folder);
    assert!(!ran.status.success());
    assert!(text(&ran.stderr).contains("needs the front end written in NAWA"), "{}", text(&ran.stderr));
    let _ = std::fs::remove_dir_all(&folder);
}
