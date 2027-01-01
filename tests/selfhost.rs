// selfhost/ holds the parts of Nawa written in Nawa. The lexer there has to
// read every program, right or wrong, exactly as src/lexer.rs does
mod common;

use common::what_is_said;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

// Texts that try the corners, and the mistakes the lexer reports
const CASES: &[&str] = &[
    "\"abc", "\"ab\n\"", "/* open", "/* a */ x /*/", "0x", "0b2", "0xFG", "0x_1", "1_", "1__2",
    "1_000.5_0", "99999999999999999999", "0xFFFFFFFFFFFFFFFF", "0x7FFFFFFFFFFFFFFF",
    "0x8000000000000000", "9223372036854775807", "9223372036854775808",
    "11111111111111111111111111111111111111111111111111d",
    "100000000000000000000.0", "0.1 2.50 1.0 1e5 5d 5.5d 5dx 5_d", "1..3 1..<3 1.x",
    "''", "'ab'", "'", "'\\q'", "'\\u{41}'", "'\\u{}'", "'\\u{D800}'", "'\\u{110000}'",
    "'\\u{1234567}'", "'\\u41'", "\"\\u{1F600}\\e\\0\\n\\t\"", "\"\\q\"",
    "\"a${b}c\"", "\"a${\"x}y\"}c\"", "\"${ {1} }\"", "\"${\"${x}\"}\"", "\"${x\"",
    "\"${'}'}\"", "\"${\\\"q\\\"}\"", "\"$ {x}\"", "\"${a\n}\"", "\"${\"\"\"}\"",
    "\"\"\"\n  a\n    b\n  \"\"\"", "\"\"\"\r\n  a\r\n\r\n  b\\n\r\n  \"\"\"", "\"\"\"x\n\"\"\"",
    "\"\"\"\n  a\n b\n   \"\"\"", "\"\"\"\n  \\q\n  \"\"\"", "\"\"\"\n  a\\\n  \"\"\"",
    "\"\"\"\n abc", "r\"a\\b${x}\"", "r\"abc", "r\"\"\"\n  a\\q ${y}\n  \"\"\"",
    "\u{feff}var x", "a!=b x! echo!\"hi\" y!==1", "h\u{e9}llo _x x1 \u{663} x\u{663}", "@",
    "a # b", "`", "$", "\\",
    "<<= >>= **= ** *= |> | || ?? ?. ? => = == != <= >= ~ ^= &= & { }",
    "a\u{a0}b\u{2003}c\u{c}d", "\"a\tb\u{1}c\"", "'\\''", "'\"'",
    "self result test match step spawn", "////x\n//\ny",
];

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace("\r\n", "\n")
}

fn output(program: &Path, args: &[&Path]) -> String {
    let ran = Command::new(program).args(args).output().unwrap();
    assert_eq!(text(&ran.stderr), "", "{args:?}");
    text(&ran.stdout)
}

// The legacy front end has no attributes ('@deprecated'): these two fixtures of
// documentation metadata are all that is left out of the comparisons for it
fn uses_attributes(path: &Path) -> bool {
    path.ends_with("tests/docs/forms.nw") || path.ends_with("tests/docs/edges.nw")
}

fn programs(at: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(at).unwrap() {
        let path = entry.unwrap().path();
        // Systems features and `private` are in the front end in Nawa only, so there is
        // nothing to compare with (tests/native.rs and tests/private.rs test them)
        if path.is_dir() && (path.ends_with("native") || path.ends_with("library") || path.ends_with("clibrary") || path.ends_with("systems") || path.ends_with("newfront") || path.ends_with("faults") || path.ends_with("memory") || path.ends_with("private") || path.ends_with("official")) {
            continue;
        }
        if path.is_dir() {
            programs(&path, found);
        } else if path.extension().map_or(false, |e| e == "nw") && !uses_attributes(&path) {
            found.push(path);
        }
    }
}

#[test]
fn the_lexer_written_in_nawa_reads_as_the_rust_one() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let scratch = std::env::temp_dir().join(format!("nawa-selfhost-{}", std::process::id()));
    fs::create_dir_all(&scratch).unwrap();
    let mut files = Vec::new();
    for folder in ["examples", "lib", "tests", "bench", "selfhost"] {
        programs(&root.join(folder), &mut files);
    }
    for (number, case) in CASES.iter().enumerate() {
        let path = scratch.join(format!("case{number}.nw"));
        fs::write(&path, case).unwrap();
        files.push(path);
    }

    let nawa = Path::new(env!("CARGO_BIN_EXE_nawa"));
    let lexer = root.join("selfhost/lex.nw");
    // The same lexer, built, when clang is there
    let built = scratch.join(if cfg!(windows) { "lex.exe" } else { "lex" });
    let made = Command::new(nawa).arg("build").arg(&lexer).arg("-o").arg(&built).output().unwrap();
    let said = text(&made.stderr);
    let has_clang = !said.contains("cannot run 'clang'")
        || std::env::var_os("NAWA_REQUIRE_CLANG").is_some();
    if has_clang {
        assert!(made.status.success(), "{said}");
    }

    for file in &files {
        let wanted = output(nawa, &[Path::new("tokens"), file]);
        assert_eq!(output(nawa, &[&lexer, file]), wanted, "{}", file.display());
        if has_clang {
            assert_eq!(output(&built, &[file]), wanted, "built: {}", file.display());
        }
    }
    let _ = fs::remove_dir_all(scratch);
}

// The parser in Nawa builds the same tree as src/parser.rs, or reports the
// same mistake at the same place: for expressions, pieces of code, small files
// with every kind of declaration, and every .nw file of the project
#[test]
fn the_parser_written_in_nawa_builds_the_same_trees() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let nawa = Path::new(env!("CARGO_BIN_EXE_nawa"));
    let parser = root.join("selfhost/parse.nw");

    // The parser built, when clang is there
    let scratch = std::env::temp_dir().join(format!("nawa-parser-{}", std::process::id()));
    fs::create_dir_all(&scratch).unwrap();
    let built = scratch.join(if cfg!(windows) { "parse.exe" } else { "parse" });
    let made = Command::new(nawa).arg("build").arg(&parser).arg("-o").arg(&built).output().unwrap();
    let said = text(&made.stderr);
    let clang = !said.contains("cannot run 'clang'")
        || std::env::var_os("NAWA_REQUIRE_CLANG").is_some();
    if clang {
        assert!(made.status.success(), "{said}");
    }

    // All the .nw files as one input, with "---" between them
    let mut all = Vec::new();
    for folder in ["examples", "lib", "tests", "bench", "selfhost"] {
        nawa_files(&root.join(folder), &mut all);
    }
    all.sort();
    assert!(all.len() > 50, "{}", all.len());
    let everything = scratch.join("everything.txt");
    let sources: Vec<String> = all.iter()
        .map(|f| fs::read_to_string(f).unwrap().replace('\r', "").trim_start_matches('\u{feff}').into())
        .collect();
    fs::write(&everything, sources.join("\n---\n")).unwrap();

    let kinds = [
        ("expressions", root.join("tests/expressions.txt")),
        ("statements", root.join("tests/statements.txt")),
        ("tree", root.join("tests/declarations.txt")),
        ("tree", everything.clone()),
    ];
    for (kind, cases) in kinds {
        let wanted = output(nawa, &[Path::new(kind), &cases]);
        // What each line of the output is about: a line of the file, or a
        // piece between "---"
        let written = fs::read_to_string(&cases).unwrap().replace('\r', "");
        let about: Vec<&str> = match kind {
            "expressions" => written.lines().filter(|l| !l.trim().is_empty()).collect(),
            _ => written.split("\n---\n").collect(),
        };
        // A tree takes a line for each declaration, with "---" between files;
        // the other two write one line for each case
        let parts = |output: &str| -> Vec<String> {
            match kind {
                "tree" => output.split("---\n").map(|p| p.replace('\r', "")).collect(),
                _ => output.lines().map(String::from).collect(),
            }
        };
        let wanted = parts(&wanted);
        assert_eq!(wanted.len(), about.len(), "{kind}");
        let same = |found: String, how: &str| {
            let found = parts(&found);
            for ((case, wanted), found) in about.iter().zip(&wanted).zip(&found) {
                assert_eq!(found, wanted, "{how}: {case}");
            }
            assert_eq!(found.len(), about.len(), "{how}");
        };
        let mut args = vec![parser.as_path()];
        if kind != "expressions" {
            args.push(Path::new(kind));
        }
        args.push(&cases);
        same(output(nawa, &args), "run");
        if clang {
            same(output(&built, &args[1..]), "built");
        }
    }
    let _ = fs::remove_dir_all(scratch);
}

// Every .nw file under a folder
fn nawa_files(folder: &Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        // Systems features and `private` are in the front end in Nawa only, so there is
        // nothing to compare with (tests/native.rs and tests/private.rs test them)
        if path.is_dir() && (path.ends_with("native") || path.ends_with("library") || path.ends_with("clibrary") || path.ends_with("systems") || path.ends_with("newfront") || path.ends_with("faults") || path.ends_with("memory") || path.ends_with("private") || path.ends_with("official")) {
            continue;
        }
        if path.is_dir() {
            nawa_files(&path, found);
        } else if path.extension().map_or(false, |e| e == "nw") && !uses_attributes(&path) {
            found.push(path);
        }
    }
}

// Small programs for the loader and the macros, mistakes included. A "@name"
// line starts another file of the same program
const PROGRAMS: &[&str] = &[
    "import Nawa.IO;\nboom! 1;\n",
    "echo! 1;\n",
    "import Nawa.IO;\nmacro a!(x as Expr)\n    a! x;\nend\n",
    "import Nawa.IO;\nmacro set!(a as Expr, b as Expr)\n    a = b;\nend\nvar x = 1;\nset! x, 2;\nset! 1, x;\n",
    "import Nawa.IO;\nmacro a!(x as Expr)\n    echo! x;\nend\na! 1, 2;\n",
    "import Nawa.IO;\nmacro a!(x as Expr)\n    var x = 1;\nend\n",
    "import Nawa.IO;\nmacro a!()\n    echo! y;\nend\n",
    "import Nawa.IO;\nmacro a!()\n    echo! self;\nend\n",
    "import Nawa.IO;\nmacro a!()\n    var f = function () as Int => 1;\nend\n",
    "import Nawa.IO;\nmacro a!()\n    return;\nend\n",
    "import Nawa.IO;\nmacro a!()\n    break;\nend\n",
    "import Nawa.IO;\nmacro a!()\n    echo! 1;\nend\nmacro a!()\nend\n",
    // Two bad definitions: the first one written is reported
    "import Nawa.IO;\nmacro b!()\n    echo! q;\nend\nmacro a!()\n    echo! p;\nend\n",
    "import Nawa.IO;\nmacro a!(n as Expr)\n    for i in 0..<n do\n        if i == 2 then break; end\n        \
     echo! i;\n    end\nend\na! 5;\na! 3;\n",
    "import Nawa.IO;\nmacro a!(n as Expr, low as Expr)\n    var x = 0;\n    match n\n        \
     case low..10 then echo! x;\n        else echo! low;\n    end\nend\na! 5, 1;\n",
    "import Nawa.IO;\nmacro twice!(x as Expr)\n    echo! x;\n    echo! x;\nend\n\
     var g = function (n as Int) as Void\n    twice! n;\nend;\n",
    "import Nawa.IO;\nvar g = function (n as Int) as Void\n    nothing! n;\nend;\n",
    "import Nawa.Nothing;\n",
    "var x = 1;\nfunction main(args as Array of String) as Void\nend\n",
    "var x = ;\n",
    "var x = \"abc\n",
    // A program's own names win over the newer modules
    "import Nawa.Random;\nimport Nawa.Tasks;\nimport Nawa.IO;\nclass Task\nend\nclass Random\nend\n",
    "import Nawa.IO;\nimport shop.Order as o;\nimport util;\nvar t = new o.Item(\"a\");\n\
     echo! o.total([t]) + helper() + o.LIMIT;\nvar s as o.Item? = none;\n\
     @shop/Order.nw\nimport util;\nclass Item\n    public\n        property name as String;\n        \
     function Item(name as String) as Self\n            self.name = name;\n        end\n    end\nend\n\
     function total(items as Array of Item) as Int\n    var total = items.length;\n    \
     var f = function (x as Int) as Int => x + total + LIMIT;\n    return f(0);\nend\n\
     const LIMIT = 3;\nenum Color\n    define RED;\nend\nmacro say!(x as Expr)\n    var twice = x;\nend\n\
     @util.nw\nfunction helper() as Int\n    return 1;\nend\n",
    "import Nawa.IO;\nimport lib as l;\necho! l.missing(1);\n@lib.nw\nfunction f() as Int\n    return 1;\nend\n",
    "import lib;\n@lib.nw\nvar x = 1;\n",
    "import lib;\n",
    // Other names of types
    "import Nawa.IO;\nimport Nawa.Types.*;\ntype Shorts = Array of Short;\ntype Grid = Array of Shorts;\n\
     var g as Grid = [];\nvar b as Byte = Byte(1);\nvar n as Integer = 2;\n",
    "type A = B;\ntype B = Array of A;\n",
    "type A = Int;\ntype A = String;\n",
    // Generic classes and functions, and their mistakes
    "import Nawa.IO;\nclass Box of T\n    public\n        property item as T;\n        \
     function Box(item as T) as Self\n            self.item = item;\n        end\n    end\nend\n\
     function boxed of T(x as T) as Box of T\n    return new Box of T(x);\nend\n\
     var a = boxed of Int(1);\nvar b as Box of Box of String? = new Box of Box of String?(new Box of String?(null));\n",
    "enum Option of T\n    define Some(value as T);\n    define None;\nend\nvar a as Option of Int;\n",
    "class Box of T\nend\nvar a as Box;\n",
    "class Box of T\nend\nvar a = new Box();\n",
    "class Box of T\nend\nvar a as Box of (Int, Int);\n",
    "class Box\nend\nvar a = new Box of Int();\n",
    "class Box of T\nend\nclass Box of U\nend\n",
    "class Box of T\n    public\n        property next as Box of Box of T?;\n    end\nend\nvar a as Box of Int?;\n",
    "class Box of T\nend\nfunction f of T(x as T) as Box of T\n    return new Box of T();\nend\nvar a = f(1);\n",
    "function f of T(x as T) as T\n    return x;\nend\nvar a = g of Int(1);\n",
    // "params", shared variables and functions copied for each call
    "import Nawa.IO;\nfunction sum(start as Int, params rest as Array of Int) as Int\n    return start;\nend\n\
     function add(a, b)\n    return a + b;\nend\nfunction outer(n as Int) as Int\n    var total = 0;\n    \
     var f = function () as Void\n        total += n;\n        n += 1;\n    end;\n    f();\n    return total + n;\nend\n\
     echo! sum(1, 2, 3);\necho! sum(1);\necho! add(1, 2);\n",
    // Interfaces: inheritance, default bodies, contracts and their mistakes
    "interface A\n    function f(x as Int) as Int\n        requires x > 0;\nend\n\
     interface B inherits A\n    function g() as Int\n        return self.f(1);\n    end\n    function h() as Void\n    end\nend\n\
     class C implements B\n    public\n        function f(x as Int) as Int\n            return x;\n        end\n    end\nend\n\
     class D inherits C\nend\n",
    "interface A inherits B\nend\ninterface B inherits A\nend\n",
    "interface A inherits Z\nend\n",
    "interface A\n    function f() as Int;\n    function f() as Int;\nend\n",
    "interface A\n    function f() as Int;\nend\ninterface B\n    function f() as String;\nend\ninterface C inherits A, B\nend\n",
    "interface A\n    function f() as Int\n        return 1;\n    end\nend\ninterface B\n    function f() as Int\n        return 2;\n    end\nend\n\
     interface C inherits A, B\nend\n",
    "interface A\n    function f() as Int\n        return 1;\n    end\nend\ninterface B\n    function f() as Int\n        return 2;\n    end\nend\n\
     class C implements A, B\nend\n",
    "interface A\n    function f(x as Int) as Void\n        requires x > 0;\nend\n\
     open class P\n    public\n        open function f(x as Int) as Void\n        end\n    end\nend\n\
     class C inherits P implements A\nend\n",
    // What "Serializable" writes, and when it refuses
    "import Nawa.Json;\nenum Color as String\n    define Red as \"r\";\nend\nrecord P(name as String, tags as Array of String?, \
     color as Color, extra as Map of (String, Int), n as Int = 3) implements Serializable\nend\n\
     class Q implements Serializable\n    public\n        property inner as P?;\n        property x as Float = 1.0;\n    end\nend\n",
    "import Nawa.Json;\nclass Q implements Serializable\n    public\n        property f as Array of Set of Int? = null;\n    end\nend\n",
    "import Nawa.Json;\nopen class P\nend\nclass Q inherits P implements Serializable\nend\n",
];

// The loader and the macro expansion in Nawa give the same program as
// src/loader.rs and src/expand.rs, the standard library included
// Mistakes the checker finds in the declarations alone
const DECLARATIONS: &[&str] = &[
    "function String() as Void end",
    "function f() as Void end function f() as Void end",
    "class Int public end end",
    "class A public end end enum A as Int define B as 1; end",
    "class A public var x as Int; function x() as Void end end end",
    "interface I function f() as Void; end class I public end end",
    "enum E as Int define A as 1; define B as 1; end",
    "enum E as Int define A as \"x\"; end",
    "class A inherits B public end end",
    "class A inherits B public end end class B inherits A public end end",
    "class B public end end class A inherits B public end end",
    "open class B public var x as Int; end end class A inherits B public var x as Int; end end",
    "open class B public open function f() as Void end end end \
     class A inherits B public function f() as Void end end end",
    "open class B public function f() as Void end end end \
     class A inherits B public override function f() as Void end end end",
    "open class B public open function f() as Void end end end \
     class A inherits B public override function f(x as Int) as Void end end end",
    "class A public override function f() as Void end end end",
    "abstract class A public abstract function f() as Void; end end class B inherits A public end end",
    "interface I function f() as Int; end class A implements I public end end",
    "class A implements Missing public end end",
    "open class B public var x as Int; open function f() as Void end end end \
     class A inherits B public var y as Int; override function f() as Void end end end",
];

// Calls that need copies, tasks, loops over channels, and mistakes that are
// only found inside a copy
const PREPARED: &[&str] = &[
    "function add(a, b) return a + b; end \
     function main() as Void var x = add(1, 2); var y = add(\"a\", \"b\"); var z = add(3, 4); end",
    "function add(a, b) return a + b; end function main() as Void var x = add(1, \"b\"); end",
    "function twice(a) return a * 2; end function quad(a) return twice(twice(a)); end \
     function main() as Void var x = quad(2); var y = quad(1.5); end",
    "function big of T as Comparable(a as T, b as T) as T if a > b then return a; end return b; end \
     function main() as Void var x = big(1, 2); var y = big(\"a\", \"b\"); end",
    "function one() as Int return 1; end function nothing() as Void end \
     function main() as Void var a = spawn one(); var b = spawn nothing(); var c = a.wait() + 1; end",
    "function main() as Void var c = new Channel of Int(2); c.send(1); c.close(); \
     for x in c do for y in c do var z = x + y; end end end",
    "class A public function run() as Int return 2; end end end \
     function main() as Void var a = new A(); var t = spawn a.run(); var n = t.wait(); end",
];

#[test]
fn the_templates_written_in_nawa_give_the_same_program() {
    same_as_rust("ready.nw", "prepared", &[], PREPARED);
}

// The part of the language that the compiler in Nawa handles so far
const LOWERED: &[&str] = &[
    "import Nawa.IO; function fib(n as Int) as Int if n < 2 then return n; end \
     return fib(n - 1) + fib(n - 2); end function main() as Void echo! fib(10); end",
    "import Nawa.IO; function f(a as Int) as Int var s = 0; for i in 0..<a do \
     if i % 2 == 0 then s += i; else s -= 1; end end while s > 10 do s = s / 2; end return s; end \
     function main() as Void echo! f(20); end",
    "import Nawa.IO; function main() as Void var i = 0; while true do i += 1; \
     if i > 3 and i < 9 or not (i != 2) then continue; end if i == 10 then break; end end \
     for k in 1..3 do echo! \"k = ${k} and ${i * 2}\"; end end",
    "import Nawa.IO; function half(x as Float) as Float return x / 2.0; end \
     function show(label as String, on as Bool) as Void echo! label + \"!\\n\"; \
     if on then return; end echo! -1; end \
     function main() as Void var x as Float = half(Float(7)); echo! Int(x); \
     show(String(x), x >= 1.5); const y = 2 ** 10; echo! y << 2 | 1; end",
    r##"import Nawa.IO;
function total(xs as Array of Int) as Int
    var s = 0;
    for x in xs do
        s += x;
    end
    return s;
end
function main() as Void
    var xs = [1, 2, 3];
    var empty as Array of Int = [];
    xs.add(4);
    empty.add(total(xs));
    xs[0] = 10;
    xs[1] += xs[2] * 2;
    echo! total(xs) + xs.length + empty.length;
    echo! xs.contains(10);
    echo! xs.removeAt(0);
    var part = xs[0..<2];
    echo! part;
    xs.sort();
end"##,
    r##"import Nawa.IO;
function words(line as String) as Array of String
    return line.trim().split(" ");
end
function main() as Void
    var made = words(" a bb c ");
    var grid as Array of Array of Int = [[1], []];
    grid[0].add(2);
    grid[1] = [3, 4];
    echo! grid[1][0] + grid.length;
    echo! made.joinText(",").toUpper().replace("A", "x").repeat(2);
    echo! made[1].length;
    echo! made[1][0];
    var n = 0;
    for c in "a b" do
        if c == ' ' or c == '\n' or c.isDigit() then
            n += c.code();
        end
    end
    echo! "${n} ${made} ${grid}".startsWith("1");
end"##,
    r##"import Nawa.IO;
open class Animal
    public
        property name as String = "x";
        function Animal(n as String) as Self
            self.name = n;
        end
        open function sound() as String
            return "?";
        end
        function twice(k as Int) as Int
            return k * 2;
        end
        function rename(n as String)
            self.name = n;
        end
    end
end
class Dog inherits Animal
    private
        var barks as Int = 0;
    end
    public
        function Dog() as Self
            super("dog");
        end
        override function sound() as String
            self.barks += 1;
            return self.helper() + super.sound();
        end
    end
    private
        function helper() as String
            return "woof ${self.barks}";
        end
    end
end
function main() as Void
    var a as Animal = new Dog();
    a.rename("b");
    echo! a.sound() + a.name;
    echo! a.twice(4);
end"##,
    r##"import Nawa.IO;
open class Base
    public
        property count as Int = 1;
        property log as Array of String = [];
        function note(what as String)
            self.log.add(what);
        end
        open function find(n as Int) as Int
            for i in 0..<n do
                if i == self.count then
                    return i;
                end
            end
            return -1;
        end
    end
end
open class Middle inherits Base
    public
    end
end
class Leaf inherits Base
    private
        var total as Int = 5;
    end
    public
        function add(other as Leaf)
            self.total += other.total;
            self.count += 2;
            other.count = self.count * 3;
        end
        override function find(n as Int) as Int
            return super.find(n) + self.total;
        end
    end
end
class Empty
end
function use(b as Base) as Int
    b.note("x");
    return b.find(10);
end
function main() as Void
    var all as Array of Base = [new Base(), new Leaf()];
    var leaf = new Leaf();
    leaf.add(new Leaf());
    all.add(leaf);
    for one in all do
        echo! use(one) + one.count + one.log.length;
    end
    var e = new Empty();
    echo! leaf.log;
end"##,
    "import Nawa.IO; function half(n as Int, d as Int = 2) as Int requires d != 0 \
     ensures result * d <= n and old(n) == n return n / d; end \
     function greet(name as String = \"you\", times as Int = 1) as Void for i in 1..times do \
     echo! name; end end function main() as Void echo! half(10); var q = half(d = 3, n = 9); echo! q; \
     greet(); greet(times = 2); assert half(8) == 4; end",
    "import Nawa.IO; open class Animal private var name as String; end public \
     function Animal(name as String = \"x\") as Self requires name != \"\" self.name = name; end \
     open function intro() as String return self.name; end open function eat(n as Int = 1) as Int \
     requires n > 0 return n; end end end class Dog inherits Animal public function Dog() as Self \
     super(\"Rex\"); end override function eat(n as Int) as Int return n * 2; end end end \
     function main() as Void var a as Animal = new Dog(); echo! a.intro(); echo! a.eat(); \
     var n = a.eat(3); assert n > 1; assert n == 6; end",
    r##"import Nawa.IO;

open class Box
    public
        property label as String? = null;
        property value as Int = 0;

        function show() as String
            return self.label ?? "none";
        end
    end
end

function find(n as Int) as Int?
    if n > 0 then
        return n;
    end
    return null;
end

function pick(a as String?, b as String?) as String
    var c = a ?? b;
    return c ?? "x";
end

function main() as Void
    var x = find(3);
    var y as Int? = find(-1);
    echo! x ?? 0;
    if x != null then
        echo! x + 1;
        echo! "x is ${x}";
        x += 2;
        x = null;
    end
    if null == y then
        y = 5;
    end
    var b as Box? = new Box();
    echo! b?.show() ?? "no box";
    echo! b?.value ?? 0;
    var names as Array of String? = ["a", null];
    for one in names do
        echo! one ?? "-";
    end
    echo! pick(null, "q");
    var t as String? = "hi";
    if t != null then
        echo! t.length;
    end
    echo! y == 5;
    echo! x == null;
end"##,
    r##"import Nawa.IO;

open class Animal
    public
        open function sound() as String
            return "...";
        end
    end
end

class Dog inherits Animal
    public
        property friend as Animal? = null;
        property tags as Array of String? = [];
        property age as Int? = null;

        override function sound() as String
            return "Woof";
        end

        function older(by as Int? = null) as Int?
            var a = self.age;
            if a == null then
                return by;
            end
            return a + (by ?? 1);
        end
    end
end

function talk(a as Animal? = null) as Void
    echo! a?.sound() ?? "nobody";
    if a != null then
        echo! a.sound();
    end
end

function main() as Void
    var d = new Dog();
    talk();
    talk(d);
    talk(null);
    d.friend = new Dog();
    d.age = 3;
    d.age = d.older(2);
    echo! d.older() ?? -1;
    var f = d.friend;
    if f != null then
        echo! f.sound() + "!";
        talk(f);
    end
    var tags = d.tags;
    echo! tags.length;
    d.tags = ["a", "b"];
    tags = d.tags;
    if tags.length > 0 then
        for t in tags do
            echo! t ?? "?";
        end
        echo! tags[0] ?? "?";
        tags[1] = "z";
        echo! tags.length;
    end
    var list as Array of Int? = [1, null, 3];
    var total = 0;
    for n in list do
        total += n ?? 0;
    end
    echo! total;
    var u as String? = "go";
    var v as String? = null;
    echo! (u ?? v) ?? "none";
    echo! v ?? u ?? "both";
    d.friend?.sound();
end"##,
    r##"import Nawa.IO;
class Bad inherits Error
    public
        function Bad(m as String) as Self
            super(m);
        end
    end
end
function f(n as Int) as Int throws Bad
    if n < 0 then
        throw new Bad("neg");
    end
    return n;
end
function main() as Void
    try
        echo! f(1);
    catch e as Bad
        echo! e.message;
    end
end"##,
    r##"import Nawa.IO;

class Bad inherits Error
    public
        function Bad(m as String) as Self
            super(m);
        end
    end
end

class Empty inherits Error
    public
        property size as Int = 0;

        function Empty(size as Int) as Self throws Bad
            super("empty");
            if size < 0 then
                throw new Bad("size");
            end
            self.size = size;
        end
    end
end

open class Stock
    private
        var count as Int = 0;
    end

    public
        function take(n as Int) as Int throws Error
            defer echo! "taken";
            if n > 10 then
                throw new Bad("many");
            end
            self.count += n;
            return self.count;
        end

        function safe(n as Int) as Int
            try
                return self.take(n);
            catch e as Error
                echo! e.message;
            end
            return -1;
        end
    end
end

function check(n as Int) as Void throws Bad, Empty
    if n == 1 then
        throw new Bad("one");
    end
    if n == 2 then
        throw new Empty(2);
    end
end

function outer() as Int throws Error
    for i in 0..<3 do
        defer echo! "step ${i}";
        if i == 1 then
            continue;
        end
        check(i);
        if i == 2 then
            break;
        end
    end
    var s = new Stock();
    defer echo! "leaving";
    return s.take(2);
end

function main() as Void
    try
        check(1);
        echo! outer();
    catch e as Bad
        echo! "bad " + e.message;
    catch e as Empty
        echo! "empty ${e.size}";
    catch e as Error
        echo! "other " + e.message;
    end
    try
        try
            var s = new Stock();
            echo! s.safe(3);
        catch e as Error
            throw e;
        end
    catch x as Error
        echo! x.message;
    end
    defer echo! "bye";
    echo! "end";
end"##,
    r##"import Nawa.IO;

record Point(x as Int, y as Int)
    function sum() as Int
        return self.x + self.y;
    end
end

class Tally
    public
        static var count as Int = 0;
        static const LIMIT = 10;

        static function add(n as Int) as Int
            Tally.count += n;
            Tally.count += 1;
            return Tally.count;
        end
    end

    public
        function show() as Int
            return Tally.count + Tally.LIMIT;
        end
    end
end

function main() as Void
    var p = new Point(1, 2);
    var q = new Point(x = 1, y = 2);
    echo! p.x + q.y;
    echo! p.sum();
    echo! p == q;
    echo! p != q;
    echo! p;
    echo! "at ${p}";
    echo! Tally.add(3);
    echo! Tally.count;
    echo! new Tally().show();
end"##,
    r##"import Nawa.IO;

enum Color as Int
    define Red as 1;
    define Green as 2;
    define Blue as 3;
end

enum Shape
    define Circle(r as Int);
    define Box(w as Int, h as Int);
    define Empty;

    function area() as Int
        return match self
            case Circle(r) => 3 * r * r;
            case Box(w, h) => w * h;
            case Empty => 0;
        end;
    end
end

function name(n as Int) as String
    match n
        case 1 then
            return "one";
        case 2, 3 then
            return "few";
        case 4..9 when n > 5 then
            return "more";
        else
            return "many";
    end
end

function main() as Void
    var c = Color.Green;
    echo! c == Color.Green;
    echo! match c
        case Color.Red => "r";
        case Color.Green => "g";
        else => "b";
    end;
    var s = Shape.Box(2, 3);
    echo! s.area();
    var t as Shape = Shape.Empty;
    echo! t == Shape.Empty;
    match s
        case Box(w, h) when w > 1 then
            echo! w + h;
        case Circle(r) then
            echo! r;
        else
    end
    var word = "hi";
    match word
        case "hi" then
            echo! 1;
        else
            echo! 2;
    end
    echo! name(5);
end"##,
    r##"import Nawa.IO;
import Nawa.Text;

function first(s as String) as Char
    return s[0];
end

function main() as Void
    var m as Map of (String, Int) = [:];
    var n = ["a": 1, "b": 2];
    m["x"] = 5;
    m["x"] = (m["x"] ?? 0) + 1;
    echo! m["x"] ?? 0;
    var got = n["a"];
    if got != null then
        echo! got + 1;
    end
    echo! n.has("a");
    echo! n.length;
    n.remove("a");
    for k in n.keys() do
        echo! k;
    end
    var s = new Set of String();
    s.add("q");
    echo! s.contains("q");
    var t = new StringBuilder();
    t.add("a");
    t.add(String(first("z")));
    echo! t.toString() + "!";
    echo! t.length;
    var c as Char = 'x';
    echo! c == 'x';
    echo! c.isDigit();
    for ch in "hi" do
        echo! ch;
    end
end"##,
    r##"import Nawa.IO;

const LIMIT = 10;
const NAME as String = "nawa";

open class Animal
end

class Dog inherits Animal
    public
        property name as String = "rex";

        static function make() as Dog
            return new Dog();
        end
    end
end

function main() as Void
    echo! LIMIT * 2;
    echo! NAME + "!";
    var a as Animal = Dog.make();
    var n as Float = 2.5;
    echo! n * 2.0;
    echo! (Int("12") ?? 0) + 1;
    echo! Float("1.5") ?? 0.0;
    var f = 5;
    f %= 3;
    echo! f << 2;
    echo! f & 3 | 4 ^ 1;
    echo! 7 / 2;
    echo! -f;
end"##,
    r##"import Nawa.IO;

open class Account
    invariant self.balance >= 0
    invariant self.balance <= self.cap and self.cap > 0

    public
        var balance as Int = 0;
        var cap as Int = 100;
        function add(n as Int) as Void
            self.balance += n;
        end

        function get() as Int
            return self.balance;
        end
    end
end

class Saver inherits Account
    invariant self.cap < 1000
end

function main() as Void
    var a = new Saver();
    a.add(5);
    echo! a.get();
    echo! a.balance;
end"##,
    r##"import Nawa.IO;

open class Base
    protected
        var total as Int = 0;
    end

    public
        open function add(n as Int) as Int
            requires n > self.total - 100
            ensures self.total >= old(self.total)

            self.total += n;
            return self.total;
        end
    end
end

class Child inherits Base
    public
        override function add(n as Int) as Int
            self.total += n * 2;
            return self.total;
        end
    end
end

record Span(low as Int, high as Int)
    invariant self.low <= self.high
end

function main() as Void
    var c = new Child();
    echo! c.add(3);
    var s = new Span(1, 2);
    echo! s.low;
end"##,
    r##"import Nawa.IO;

function tax(price as Decimal, rate as Decimal = 0.14d) as Decimal
    return price * rate;
end

function main() as Void
    var a = 1.5d;
    var b as Decimal = 2d;
    echo! a + b;
    echo! a * 3;
    echo! a > b;
    echo! tax(100d);
    echo! "total ${tax(a) + a}";
    a += 1;
    echo! -a;
    var later as Int;
    later = 4;
    echo! later;
end"##,
    r##"import Nawa.IO;

interface Named
    function name() as String;
end

interface Speaker inherits Named
    function speak() as String;

    function hello() as String
        return "hi " + self.name();
    end
end

class Dog implements Speaker
    public
        function name() as String
            return "rex";
        end

        function speak() as String
            return "woof";
        end
    end
end

function greet(s as Speaker) as String
    echo! s is Named;
    return s.hello() + " " + s.speak();
end

function main() as Void
    var d = new Dog();
    echo! greet(d);
    var all as Array of Named = [d];
    for one in all do
        echo! one.name();
    end
    var t = (1, "a");
    echo! t[0];
    var (x, y) = t;
    echo! y;
end"##,
    r##"import Nawa.IO;

function twice(x as Int) as Int
    return x * 2;
end

function apply(f as function(Int) as Int, v as Int) as Int
    return f(v);
end

class Counter
    public
        var base as Int = 10;

        function adder() as function(Int) as Int
            return function(x as Int) => x + self.base;
        end
end
end

function main() as Void
    var f = function(a as Int) => a * 2;
    var k = 3;
    var m = 4;
    var g as function(Int) as Int = function(a) => a + m + k;
    echo! f(1) + g(2);
    echo! apply(twice, 5);
    echo! apply(function(n) => n - 1, k);
    var h = new Counter().adder();
    echo! h(1);
    var show = function(s as String) as Void
        echo! s + String(k);
    end;
    show("k=");
    var nested = function(a as Int) => apply(function(b as Int) => a + b + k, 1);
    echo! nested(2);
    var pick = function(a as Int) as String
        if a > 0 then
            return "p";
        end
        return "n";
    end;
    echo! pick(1);
end"##,
    r##"import Nawa.IO;
function main() as Void
 var a = ["x","y"];
 echo! a.join(",");
 var b = a.copy();
 echo! b.length;
 var n = [1,2,3];
 echo! n.map(function(v) => v * 2).join("-");
 echo! n.filter(function(v) => v > 1).length;
 echo! "  q ".trim();
 echo! Decimal(3) + (Decimal("1.5") ?? 0d);
end"##,
    r##"import Nawa.IO;

enum K as String
    define A as "a";
    define B as "b";
end

function main() as Void
    var k = K.from("b");
    echo! k == K.B;
    var c = Char.from(65);
    echo! c ?? 'x';
    echo! '\0';
    echo! '\'';
    echo! "tab\t\"q\"";
end"##,
    r##"import Nawa.IO;
import Nawa.Types.*;

class Box
    private
        var b as Byte = 0;
    end

    public
        function put(x as Int) as Byte
            self.b = x;
            self.b += 1;
            return self.b;
        end
    end
end

function half(x as Byte) as Short
    return x / 2;
end

function main() as Void
    var a as Byte = 10;
    a = 20;
    a += 5;
    echo! half(a);
    var w as Word = Word(a + 1);
    var t = Byte("12");
    echo! t ?? 0;
    var u as UnsignedInteger64 = 5;
    u += 1;
    u = u * 2;
    echo! u;
    echo! u > 3;
    var u2 = UnsignedInteger64(7);
    echo! u2;
    var f as Float32 = Float32(1);
    f = f + 0.5;
    echo! f;
    var c as AnsiCharacter = 'a';
    echo! c;
    var s as ShortString = "hi";
    echo! s;
    var list as Array of Byte = [1, 2];
    list.add(3);
    list[0] = a + 1;
    echo! list;
    var box = new Box();
    echo! box.put(4);
end"##,
    r##"import Nawa.IO; record P(age as Byte); echo! new P(40).age;"##,
    r##"import Nawa.IO; function depth(x as Any?) as Int if x is List then
var d = 0; for item in x do
var n = depth(item); if n > d then d = n; end end return d + 1; end return 0; end
var items as List = [1, "two", true, null, [3, [4.5, []]]]; echo! items.length; echo! depth(items); items.add('c'); items[0] = 10;
var x = items[0]; if x is Int then echo! x + 1; end for item in items do if not (item is List) then echo! item; end end echo! items.contains("two"); echo! items.removeAt(1);
var inner = items[3]; if inner is List then echo! inner.length; end
var a = [1];
var any as Any = a; echo! any is List; for i in 0..300 do
var t as List = [[i], "s"]; if t.length != 2 then echo! "bad"; end end"##,
    r##"import Nawa.IO; var l as List = [1]; echo! l[5];"##,
    r##"import Nawa.IO; struct P(x as Int, y as Int); struct W(p as P);  var a = new P(1, 2); var b = a; b.x = 9; b.y += 1; echo! a; echo! b;"##,
    r##"import Nawa.IO; class P private var a as Int; var b as Int; end public function P(x as Int) as Self self.(a, b) = (x, x * 2); end function sum() as Int return self.a + self.b; end end end var kept = new P(1); for i in 1..10000 do var t = new P(i); end echo! kept.sum();"##,
    r##"import Nawa.IO; import Nawa.Math; echo! Math.abs(-4) + Math.min(3, 9) + Math.max(3, 9); echo! Math.abs(-1.5); echo! Math.max(1.0, 2.5); echo! Math.sqrt(16.0);"##,
    r##"import Nawa.IO; var s = "نوى lang"; echo! s.indexOf("l") ?? -1; echo! s.indexOf("z") == null; echo! s.indexOf("") ?? -1; echo! s.startsWith("نو"); echo! s.endsWith("x"); echo! s.replace("a", "aa"); echo! "ab".repeat(3); echo! "x".repeat(0).length; echo! "7".padLeft(3, '0'); echo! "a".padRight(3) + "|"; echo! "abc".padLeft(2); echo! ["a", "b"].join(", "); echo! 2.5.toFixed(2); echo! 2.675.toFixed(2);"##,
    r##"import Nawa.IO;

function free() as Int
    return 1;
end

extend String
    function shout() as String
        return self + "!";
    end

    function longerThan(n as Int = 3) as Bool
        return self.length > n;
    end
end

extend Array of Int
    function total() as Int
        var sum = 0;
        for x in self do
            sum += x;
        end
        return sum;
    end

    mutating function addTwice(x as Int) as Void
        self.add(x);
        self.add(x);
    end
end

class A
    public
        static function make() as Int
            return 2;
        end

        function name() as String
            return "a".shout();
        end
    end
end

function main() as Void
    echo! "hi".shout();
    echo! "hello".longerThan();
    echo! "hello".longerThan(n = 9);
    var list = [1, 2];
    list.addTwice(3);
    echo! list.total();
    echo! new A().name();
    var f = function(x as Int) => x + 1;
    echo! f(A.make() + free());
end"##,
    r##"import Nawa.IO; function half(n as Int) as Int throws if n % 2 != 0 then throw new Error("odd"); end return n / 2; end  for n in [8, 7] do var r as Result of Int = try half(n); match r case Ok(v) then echo! v; case Err(e) then echo! e.message; end echo! r.getOr(0); echo! r.isOk(); end"##,
    r##"import Nawa.IO; enum L of T define Nil; define Cons(head as T, tail as L of T); end function sum(l as L of Int) as Int match l case Nil then return 0; case Cons(h, t) then return h + sum(t); end end var n = sum(L.Cons(1, L.Cons(2, L.Nil))); match n case 1, 2 then echo! "small"; case 3..5 then echo! "middle"; else echo! n; end"##,
    r##"import Nawa.IO; class Stack of T private var items as Array of T = []; end public function push(x as T) as Void self.items.add(x); end function pop() as T? if self.items.length == 0 then return null; end return self.items.removeAt(self.items.length - 1); end end end record Pair of (K, V)(key as K, value as V); function first of T(items as Array of T) as T? if items.length == 0 then return null; end return items[0]; end function pair of (A, B)(a as A, b as B) as Tuple of (A, B) return (a, b); end var s = new Stack of Int(); s.push(1); s.push(2); echo! s.pop() ?? 0; var t as Stack of String = new Stack of String(); t.push("x"); echo! t.pop() ?? ""; var p = new Pair of (String, Int)("a", 1); echo! p; echo! p == new Pair of (String, Int)("a", 1); var n = first([5, 6]); if n != null then echo! n + 1; end var (a, b) = pair("q", 2.5); echo! a.length; echo! b + 0.5;"##,
    r##"import Nawa.IO; class S public var n as Int = 2; function with of U(f as function(Int) as U) as U return f(self.n); end static function twice of T(v as T) as Array of T return [v, v]; end end end echo! new S().with(function(x as Int) => x * 10); echo! new S().with(function(x as Int) => "n${x}"); echo! S.twice("a");"##,
    r##"import Nawa.IO; extend String function longerThan(n as Int = 3) as Bool return self.length > n; end end extend Array of T function first() as T? if self.length == 0 then return null; end return self[0]; end function has2(x as T) as Bool return self.contains(x) and self.length >= 2; end mutating function twice(x as T) as Void self.add(x); self.add(x); end end extend Array of Int function sum() as Int var t = 0; for x in self do t += x; end return t; end end echo! "Nawa".longerThan(); echo! "Nawa".longerThan(n = 5); var a as Array of Int = []; echo! a.first() ?? -1; a.twice(4); echo! a.sum(); echo! a.has2(4); echo! ["x"].first() ?? "-"; var b as Array? of Int = null; echo! b?.sum() == null;"##,
    r##"// Ranges as arrays, counting down and by steps, and ranges of characters
import Nawa.IO;

function kindOf(c as Char) as String
    return match c
        case 'a'..'z' => "lower";
        case 'A'..'Z', '0'..'9' => "other";
        else => "?";
    end;
end

function rangesSection() as Void
    echo! [1..5];
    echo! [1..<5];
    echo! "${[5..1]} ${[5..1 step -1]} ${[5..<1 step -2]} ${[0..10 step 3]}";
    echo! "${['a'..'e']} ${['e'..'a' step -2]}";
    echo! [0, 1..3, 9, ..[7]];

    var step = 3;                       // "step" is a word only after a range
    var made = [1..step];
    made.add(4);
    echo! made;

    for i in 10..1 step -step do
        echo! i;
    end
    for c in 'x'..<'z' do
        echo! c;
    end
    for i in 1..20 step 4 do
        if i == 5 then
            continue;
        end
        if i > 12 then
            break;
        end
        echo! i;
    end

    echo! "${kindOf('q')} ${kindOf('7')} ${kindOf('!')}";
    // The codes between these two that are no characters are passed over
    var gap = [Char.from(0xD7FF) ?? 'a'..Char.from(0xE000) ?? 'b'];
    echo! gap.length;
end"##,
    r##"// Functions inside functions, and function values that change what is around
import Nawa.IO;

function counterFrom(start as Int) as function() as Int
    return function() as Int
        start += 1;
        return start;
    end;
end

function localsSection()
    var next = counterFrom(10);
    next();
    echo! next();

    var steps = 0;
    var seen as Array of Int = [];
    function factorial(x as Int) as Int
        steps += 1;
        if x <= 1 then
            return 1;
        end
        seen.add(x);
        return x * factorial(x - 1);
    end
    echo! factorial(5);
    echo! "${steps} ${seen}";

    var text = "";
    function note(word as String)
        text += word;
    end
    note("a");
    note("b");
    echo! text;
end"##,
    r##"import Nawa.IO; function double(x as Int) as Int return x * 2; end function apply(a as Array of Int, f as function(Int) as Int) as Array of Int var out as Array of Int = []; for x in a do out.add(f(x)); end return out; end function map of (A, B)(a as Array of A, f as function(A) as B) as Array of B var out as Array of B = []; for x in a do out.add(f(x)); end return out; end function adder(n as Int) as function(Int) as Int return function(x as Int) => x + n; end class C private var k as Int = 5; end public var op as function(Int) as Int = double; function all(a as Array of Int) as Array of Int return apply(a, function(x as Int) => x + self.k); end end end var r = apply([1, 2], double); echo! r[0] + r[1]; echo! adder(10)(1); var k = 3; var f = function(x as Int) => x * k; k = 100; echo! f(2); var s = map([1, 2], function(x as Int) => "n${x}"); echo! s[1]; var c = new C(); echo! c.all([1])[0]; echo! c.op(4); var say = function(t as String) as Void echo! t; end; say("hi"); var ops = ["d": double]; var g = ops["d"]; if g != null then echo! g(21); end var nested = function(a as Int) => function(b as Int) => a + b + k; echo! nested(1)(2); for i in 0..300 do var h = adder(i); if h(1) != i + 1 then echo! "bad"; end end"##,
    r##"import Nawa.IO; function span(a as Array of Int) as Tuple of (Int, Int) return (a[0], a[a.length - 1]); end var (low, high) = span([3, 5, 9]); echo! low + high; var p = ("Ahmed", 40); echo! p[0].length; echo! p[1] + 1; var t as Tuple of (String?, List, Any) = (null, [1, "a"], 2.5); echo! t[0] ?? "none"; echo! t[1].length; var many as Array of Tuple of (Int, String) = [(1, "a"), (2, "b")]; for row in many do var (n, s) = row; echo! "${n}${s}"; end"##,
    r##"import Nawa.IO; var line = Console.readLine(); var sum = 0; while line != null do sum += Int(line) ?? 0; line = Console.readLine(); end echo! sum;"##,
    r##"import Nawa.IO; import Nawa.Decimal; var q = 3; var p = 2.50d; echo! p * q; echo! q * p; echo! q - p; echo! 10 / 4d; echo! p % 2; var t = 0d; t += q; t *= 2; t -= 1; echo! t; t /= 2; echo! t; echo! p > 2; echo! 3 <= p; echo! 5d == 5; echo! 5 != 5.00d; var m as Decimal? = 4d; echo! m == 4; var n as Int? = null; echo! n == p;"##,
    r##"import Nawa.IO; import Nawa.Types.*; var big = UnsignedInteger64("18446744073709551615") ?? UnsignedInteger64(0); echo! big; var u as UnsignedInteger = 5; u += 10; u *= 2; echo! u; echo! u / 4; echo! u > 29; echo! u == 30; echo! big >> 60; echo! Int(u) + 1; var list as Array of UnsignedInteger64 = [u, 1]; list.sort(); echo! list[0]; var a as Any = u; echo! a is UnsignedInteger64;"##,
    r##"// A small invoice: Decimal for money, StringBuilder for the printout
import Nawa.IO;
import Nawa.Text;

record Line(name as String, price as Decimal, quantity as Int);

class Invoice
    invariant self.total >= 0d

    private
        var lines as Array of Line = [];
        var total as Decimal = 0d;
    end

    public
        function add(line as Line) as Void
            requires line.price > 0
            requires line.quantity > 0
            ensures self.total == old(self.total) + line.price * line.quantity

            self.lines.add(line);
            self.total += line.price * line.quantity;
        end

        function print(taxRate as Decimal) as String
            requires taxRate >= 0d

            var out = new StringBuilder();
            var rule = "-".repeat(36);
            out.addLine("Item".padRight(14) + "Qty".padLeft(6) + "Amount".padLeft(16));
            out.addLine(rule);
            for line in self.lines do
                var amount = line.price * line.quantity;
                out.addLine(line.name.padRight(14)
                    + String(line.quantity).padLeft(6)
                    + amount.toFixed(2).padLeft(16));
            end
            out.addLine(rule);

            var tax = (self.total * taxRate).round(2);
            out.addLine("Total".padRight(20) + self.total.toFixed(2).padLeft(16));
            out.addLine("Tax".padRight(20) + tax.toFixed(2).padLeft(16));
            out.addLine("Due".padRight(20) + (self.total + tax).toFixed(2).padLeft(16));
            return out.toString();
        end
    end
end

// "name,price,quantity" gives a Line, or null if the text is not one
function parse(text as String) as Line?
    var parts = text.split(",");
    if parts.length != 3 then
        return null;
    end
    var price = Decimal(parts[1]);
    var quantity = Int(parts[2].trim());
    if price == null or quantity == null then
        return null;
    end
    if price <= 0 or quantity <= 0 then
        return null;
    end
    return new Line(parts[0].trim(), price, quantity);
end

function main(args as Array of String) as Void
    var input = """
        Switch, 149.99, 2
        Patch cable, 3.50, 24
        Router, 320, 1
        Broken line
        """;

    var invoice = new Invoice();
    for row in input.split("\n") do
        var line = parse(row);
        if line != null then
            invoice.add(line);
        else
            echo! "skipped: ${row}";
        end
    end

    echo! invoice.print(0.05d);
end"##,
];

#[test]
fn the_compiler_written_in_nawa_writes_the_same_nir() {
    same_as_rust("ir.nw", "ir", &[], LOWERED);
}

#[test]
fn the_loader_written_in_nawa_builds_the_same_program() {
    same_as_rust("link.nw", "linked", &[], PROGRAMS);
}

#[test]
fn the_checker_written_in_nawa_finds_the_same_declarations() {
    same_as_rust("check.nw", "declarations", &["declarations"], DECLARATIONS);
}

// The whole type checker: the same first mistake as src/checker.rs, or "ok",
// and the same copies of functions asked for. tests/mistakes.txt holds small
// programs with one mistake each, separated by "---" lines
#[test]
fn the_checker_written_in_nawa_finds_the_same_mistakes() {
    let all = include_str!("mistakes.txt").replace("\r\n", "\n");
    let programs: Vec<&str> = all.split("\n---\n").collect();
    same_as_rust("check.nw", "checked", &[], &programs);
}

// Only the front end in Nawa says how wide the items of an array are
// ("newpacked Byte [...]"). The Rust one writes "newarray [...]" for the same
// array, so the width is left out before the two are compared
fn layout_dropped(output: String) -> String {
    let mut pieces = output.split("newpacked ");
    let mut text = pieces.next().unwrap_or("").to_string();
    for piece in pieces {
        let from = piece.find('[').unwrap_or(0);
        text.push_str("newarray ");
        text.push_str(&piece[from..]);
    }
    text
}

// A dump of a mistake as "error L:C-L2:C2: message" says where the expression
// is; the Rust one says the line only. When they differ so, the lines are
// compared
fn ranges_dropped(found: String, wanted: String) -> (String, String) {
    // "error 4:9-4:17: m" and "error 4:1: m" as "error line 4: m"
    fn by_line(said: &str) -> Option<String> {
        let (first, rest) = said.split_once(": ")?;
        let line = first.strip_prefix("error ")?.split_once(':')?.0;
        line.parse::<usize>().ok()?;
        Some(format!("error line {line}: {rest}"))
    }
    // It also names the macro of the program a copied expression came from
    let found = match found.split_once(" (in the copy of macro '") {
        Some((before, after)) => {
            let rest = after.split_once("')").map_or("", |(_, rest)| rest);
            format!("{before}{rest}")
        }
        None => found,
    };
    let exact = found.strip_prefix("error ").and_then(|said| said.split_once(": "))
        .is_some_and(|(place, _)| place.contains('-') && place.starts_with(|c: char| c.is_ascii_digit()));
    if !exact {
        return (found, wanted);
    }
    let found = by_line(&found).unwrap_or(found);
    let wanted = by_line(&wanted).unwrap_or(wanted);
    (found, wanted)
}

// Runs "selfhost/<script>" and "nawa <command>" on every program of the project
// and on each of "programs": both must write the same
// "more" are words given to the script after the file
fn same_as_rust(script: &str, command: &str, more: &[&str], programs: &[&str]) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let nawa = Path::new(env!("CARGO_BIN_EXE_nawa"));
    let link = root.join("selfhost").join(script);
    let library = root.join("lib/Nawa");
    let scratch = std::env::temp_dir().join(format!("nawa-{command}-{}", std::process::id()));
    fs::create_dir_all(&scratch).unwrap();
    let built = scratch.join(if cfg!(windows) { "self.exe" } else { "self" });
    let made = Command::new(nawa).arg("build").arg(&link).arg("-o").arg(&built).output().unwrap();
    let said = text(&made.stderr);
    let clang = !said.contains("cannot run 'clang'")
        || std::env::var_os("NAWA_REQUIRE_CLANG").is_some();
    if clang {
        assert!(made.status.success(), "{said}");
    }

    let mut files = Vec::new();
    // The first step of the compiler handles a part of the language only, so
    // of the project it is run on its own source: the compiler compiles itself
    if command == "ir" {
        files.push(root.join("selfhost/ir.nw"));
        // Programs where the checker reuses what it found in earlier rounds
        nawa_files(&root.join("tests/reuse"), &mut files);
        // Expressions that read the same and must be checked differently
        nawa_files(&root.join("tests/identity"), &mut files);
    } else {
        for folder in ["examples", "tests", "bench", "selfhost"] {
            nawa_files(&root.join(folder), &mut files);
        }
    }
    files.sort();
    for (number, program) in programs.iter().enumerate() {
        let folder = scratch.join(format!("program{number}"));
        for (place, part) in program.split('@').enumerate() {
            // The first part is the main file, the others say their names
            let (name, source) = match place {
                0 => ("main.nw", part),
                _ => part.split_once('\n').unwrap(),
            };
            let path = folder.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, source).unwrap();
        }
        files.push(folder.join("main.nw"));
    }

    // What the system says about a missing file differs, so only the start of
    // that message is compared
    let comparable = |output: String| match output.strip_prefix("error cannot load module ") {
        Some(rest) => rest.split(':').next().unwrap_or("").to_string(),
        None => layout_dropped(output),
    };
    for file in &files {
        let wanted = comparable(output(nawa, &[Path::new(command), file]));
        let mut words: Vec<&Path> = vec![&library, file];
        words.extend(more.iter().map(Path::new));
        let mut interpreted: Vec<&Path> = vec![&link];
        interpreted.extend(&words);
        let (found, same) = ranges_dropped(comparable(output(nawa, &interpreted)), wanted.clone());
        assert_eq!(found, same, "{}", file.display());
        if clang {
            let (found, same) = ranges_dropped(comparable(output(&built, &words)), wanted.clone());
            assert_eq!(found, same, "built: {}", file.display());
        }
    }
    let _ = fs::remove_dir_all(scratch);
}

// Programs within what selfhost/Llvm.nw handles so far, mistakes while running
// included
const BUILT: &[&str] = &[
    r##"import Nawa.IO;
function fib(n as Int) as Int
    if n < 2 then return n; end
    return fib(n - 1) + fib(n - 2);
end
function main() as Void
    var i = 0;
    while i < 5 do
        echo! fib(i);
        i += 1;
    end
    echo! i / 2 > 1 and not false;
    echo! 7.5 * 2.0;
end"##,
    r##"import Nawa.IO;
function add(a as Float, b as Float) as Float
    return a + b;
end
function even(n as Int) as Bool
    return n % 2 == 0;
end
function say() as Void
    echo! "سلام \"Nawa\"\t\\ done\nx";
end
function main() as Void
    say();
    echo! add(0.1, 0.2);
    echo! add(-1.5, 100000000000000000000.0);
    echo! 0.000001 * 3.0;
    echo! even(4) or even(3);
    echo! -(5);
    echo! 7 % -3;
    echo! 1.0 / 0.0;
    var x = 0;
    for i in 0..10 do
        if i == 3 then continue; end
        if i == 8 then break; end
        x += i;
    end
    echo! x;
end"##,
    r##"import Nawa.IO;
function main() as Void
    var a = 9223372036854775807;
    echo! 1;
    a += 1;
end"##,
    r##"import Nawa.IO;
function f(n as Int) as Int
    return 10 / n;
end
function main() as Void
    echo! f(2);
    echo! f(0);
end"##,
    r##"import Nawa.IO;
function f(n as Int) as Int
    return f(n + 1);
end
function main() as Void
    echo! f(0);
end"##,
    r##"import Nawa.IO;
function main() as Void
    echo! "one";
    echo! "two";
end"##,
    r##"import Nawa.IO;
function greet(name as String, n as Int) as String
    var text = "hi " + name;
    for i in 0..<n do
        text += "!";
    end
    return text;
end
function main() as Void
    var all = "";
    for i in 0..<3000 do
        var a = greet("x${i}", i % 4);
        var b = greet("y", 2);
        if i % 500 == 0 then
            all += a + " " + b + "; ";
        end
    end
    echo! all;
    echo! all.length;
    var s = "Nawa لغة";
    echo! s[0];
    echo! s[5..<8];
    echo! s.toUpper();
    echo! "  t  ".trim() + "|";
    echo! s.contains("لغة");
    echo! s.startsWith("x") or s.endsWith("x");
    echo! s.replace("Nawa", "نوا");
    echo! "-".repeat(5);
    echo! "7".padLeft(3, '0');
    echo! "7".padRight(3, '.');
    echo! 3.14159.toFixed(2);
    echo! '5'.isDigit();
    echo! 'a'.isLetter();
    echo! 'a'.code();
    for c in "ab" do
        echo! c;
        echo! c == 'a';
    end
    echo! "${1} ${2.5} ${true} ${'c'} ${s}";
    echo! "abc" < "abd";
    echo! s == "Nawa لغة";
    echo! s != "x";
    echo! s[20];
end"##,
    r##"import Nawa.IO;
function fill(n as Int) as Array of String
    var a as Array of String = [];
    for i in 0..<n do
        a.add("item ${i % 7}");
    end
    return a;
end
function find(a as Array of Int, x as Int) as Int?
    for i in 0..<a.length do
        if a[i] == x then return i; end
    end
    return null;
end
function main(args as Array of String) as Void
    var keep = fill(2000);
    for i in 0..<300 do
        var t = fill(20);
        keep[i] = t[i % 20] + "!";
    end
    echo! keep.length;
    echo! keep[0..<4];
    echo! keep.contains("item 3");
    keep.sort();
    echo! [keep[0], keep[keep.length - 1]].join(" ~ ");
    var nums = [5, 3, 9, 1];
    nums.sort();
    nums.add(10);
    echo! nums;
    echo! nums.removeAt(0);
    echo! nums;
    for n in nums do echo! n * 2; end
    var at = find(nums, 9);
    echo! at != null;
    if at != null then echo! at + 1; end
    echo! find(nums, 100) ?? -1;
    var grid = [[1.5, 2.0], [3.0]];
    echo! grid;
    echo! grid[1][0];
    var flags = [true, false];
    echo! "${flags} ${['a','b']}";
    var words = "a,b,c".split(",");
    echo! words.length;
    var maybe as String? = null;
    echo! maybe == null;
    echo! maybe ?? "none";
    maybe = "yes";
    echo! maybe ?? "none";
    echo! args.length;
    echo! nums[99];
end"##,
    // What reports name: a function called "script", a static method, a generic copy
    include_str!("modules/names.nw"),
    include_str!("modules/traces.nw"),
    include_str!("modules/copies.nw"),
];

// The compiler written in Nawa writes LLVM IR; what clang makes of it must do
// what the VM does
#[test]
fn programs_built_by_the_compiler_in_nawa_do_as_in_the_vm() {
    let nawa = env!("CARGO_BIN_EXE_nawa");
    let clang = std::env::var("NAWA_CLANG").unwrap_or_else(|_| "clang".into());
    if Command::new(clang).arg("--version").output().is_err() {
        assert!(std::env::var_os("NAWA_REQUIRE_CLANG").is_none(), "clang is needed");
        return;
    }
    let root = env!("CARGO_MANIFEST_DIR");
    let folder = std::env::temp_dir().join(format!("nawa-selfbuild-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let ran = |command: &mut Command| {
        let out = command.current_dir(&folder).output().unwrap();
        (out.status.code(), String::from_utf8_lossy(&out.stdout).into_owned(),
         String::from_utf8_lossy(&out.stderr).into_owned())
    };
    for (number, program) in BUILT.iter().enumerate() {
        let file = format!("p{number}.nw");
        std::fs::write(folder.join(&file), program).unwrap();
        let wrote = ran(Command::new(nawa)
            .arg(format!("{root}/selfhost/build.nw"))
            .arg(format!("{root}/lib/Nawa"))
            .arg(&file)
            .arg("p.ll"));
        assert_eq!(wrote.0, Some(0), "{program}\n{}{}", wrote.1, wrote.2);
        let linked = ran(Command::new(nawa).args(["link", "p.ll", "-o", "p.exe"]));
        assert_eq!(linked.0, Some(0), "{program}\n{}", linked.2);
        // Collecting at every allocation shows a value the collector was not told of
        let built = ran(Command::new(folder.join("p.exe")).env("NAWA_GC_STRESS", "1"));
        let vm = ran(Command::new(nawa).arg(&file));
        assert_eq!(built, vm, "{program}");
    }
    let _ = std::fs::remove_dir_all(&folder);
}

// Every feature of the language, and every way a program stops, built by the
// compiler in Nawa
#[test]
fn the_compiler_in_nawa_builds_every_feature() {
    use std::io::Write;
    use std::path::Path;
    use std::process::Stdio;
    let nawa = env!("CARGO_BIN_EXE_nawa");
    let clang = std::env::var("NAWA_CLANG").unwrap_or_else(|_| "clang".into());
    if Command::new(clang).arg("--version").output().is_err() {
        assert!(std::env::var_os("NAWA_REQUIRE_CLANG").is_none(), "clang is needed");
        return;
    }
    let root = env!("CARGO_MANIFEST_DIR");
    let scratch = std::env::temp_dir().join(format!("nawa-selfall-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    // Git on Windows may have given the files CRLF line ends
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).replace("\r\n", "\n");
    let read = |path: &Path| text(&std::fs::read(path).unwrap());
    let run = |program: &Path, args: &[&str], at: &Path, typed: &str| {
        let mut child = Command::new(program)
            .args(args)
            .current_dir(at)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let _ = child.stdin.take().unwrap().write_all(typed.as_bytes());
        child.wait_with_output().unwrap()
    };
    // "file" is built from its own folder, as error reports name it that way
    let build = |folder: &Path, file: &str| {
        let ir = scratch.join(format!("{file}.ll"));
        let program = scratch.join(format!("{file}.exe"));
        let wrote = run(Path::new(nawa), &[
            &format!("{root}/selfhost/build.nw"), &format!("{root}/lib/Nawa"), file,
            ir.to_str().unwrap(),
        ], folder, "");
        assert!(wrote.status.success(), "{file}: {}{}", text(&wrote.stdout), text(&wrote.stderr));
        let linked = run(Path::new(nawa),
            &["link", ir.to_str().unwrap(), "-o", program.to_str().unwrap()], folder, "");
        assert!(linked.status.success(), "{file}: {}", text(&linked.stderr));
        program
    };

    let all = Path::new(root).join("tests/all_features");
    let ran = run(&build(&all, "main.nw"), &["one", "two"], &scratch, "typed line\n");
    assert_eq!(text(&ran.stderr), "");
    assert_eq!(text(&ran.stdout), read(&all.join("expected.txt")));

    let failures = all.join("failures");
    for entry in std::fs::read_dir(&failures).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().map_or(true, |e| e != "nw") {
            continue;
        }
        let name = path.file_name().unwrap().to_str().unwrap();
        let ran = run(&build(&failures, name), &[], &scratch, "");
        assert_eq!(text(&ran.stdout), read(&path.with_extension("out")), "{name}");
        assert_eq!(text(&ran.stderr), read(&path.with_extension("err")), "{name}");
        assert_eq!(ran.status.code(), Some(1), "{name}");
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

// Bootstrapping: the compiler in Nawa builds itself, and what that program
// writes when it builds the compiler again is the same, byte for byte
#[test]
fn the_compiler_in_nawa_builds_itself() {
    let nawa = env!("CARGO_BIN_EXE_nawa");
    let clang = std::env::var("NAWA_CLANG").unwrap_or_else(|_| "clang".into());
    if Command::new(clang).arg("--version").output().is_err() {
        assert!(std::env::var_os("NAWA_REQUIRE_CLANG").is_none(), "clang is needed");
        return;
    }
    let root = env!("CARGO_MANIFEST_DIR");
    let selfhost = format!("{root}/selfhost");
    let library = format!("{root}/lib/Nawa");
    let scratch = std::env::temp_dir().join(format!("nawa-bootstrap-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    let at = |name: &str| scratch.join(name).to_str().unwrap().to_string();
    let run = |program: &str, args: &[&str]| {
        let out = Command::new(program).args(args).current_dir(&selfhost).output().unwrap();
        assert!(out.status.success(), "{program} {args:?}: {}{}",
            String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    };
    // The first compiler is built by the one in Rust; it builds the second
    run(nawa, &["build", "build.nw", "-o", &at("first.exe")]);
    run(&at("first.exe"), &[&library, "build.nw", &at("second.ll")]);
    run(nawa, &["link", &at("second.ll"), "-o", &at("second.exe")]);
    run(&at("second.exe"), &[&library, "build.nw", &at("third.ll")]);
    let second = std::fs::read(at("second.ll")).unwrap();
    let third = std::fs::read(at("third.ll")).unwrap();
    assert!(second == third, "the compiler built by itself writes something else");
    let _ = std::fs::remove_dir_all(&scratch);
}

// nawac: the compiler in Nawa as one command, from a .nw file to a program
#[test]
fn nawac_makes_a_program_in_one_step() {
    let nawa = env!("CARGO_BIN_EXE_nawa");
    let clang = std::env::var("NAWA_CLANG").unwrap_or_else(|_| "clang".into());
    if Command::new(clang).arg("--version").output().is_err() {
        assert!(std::env::var_os("NAWA_REQUIRE_CLANG").is_none(), "clang is needed");
        return;
    }
    let root = env!("CARGO_MANIFEST_DIR");
    let scratch = std::env::temp_dir().join(format!("nawac-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    let nawac = scratch.join(format!("nawac{}", std::env::consts::EXE_SUFFIX));
    let built = Command::new(nawa)
        .args(["build", "selfhost/nawac.nw", "-o"])
        .arg(&nawac)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    // Once set up, nawac needs no "nawa"
    let home = scratch.join("home");
    let ready = Command::new(nawa).arg("setup").arg(&home).output().unwrap();
    assert!(ready.status.success(), "{}", String::from_utf8_lossy(&ready.stderr));
    let run = |args: &[&str]| {
        Command::new(&nawac).args(args).env("NAWA_HOME", &home).current_dir(&scratch).output().unwrap()
    };

    let text = "import Nawa.IO;\nfunction main() as Void\n    echo! \"from nawac\";\nend\n";
    std::fs::write(scratch.join("hello.nw"), text).unwrap();
    let made = run(&["hello.nw"]);
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
    let program = scratch.join(format!("hello{}", std::env::consts::EXE_SUFFIX));
    let out = Command::new(&program).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n"), "from nawac\n");

    // "--fast" builds without optimisation; a deep recursion of a function with
    // many locals must still run
    let locals: String = (0..20).map(|i| format!("    var v{i} = n + {i};\n")).collect();
    let sum: Vec<String> = (0..20).map(|i| format!("v{i}")).collect();
    let text = format!(
        "import Nawa.IO;\nfunction down(n as Int) as Int\n{locals}    if n == 0 then\n        \
         return 0;\n    end\n    return down(n - 1) + ({}) * 0 + 1;\nend\n\
         function main() as Void\n    echo! down(9990);\nend\n",
        sum.join(" + ")
    );
    std::fs::write(scratch.join("deep.nw"), text).unwrap();
    let made = run(&["--fast", "deep.nw"]);
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
    let program = scratch.join(format!("deep{}", std::env::consts::EXE_SUFFIX));
    let out = Command::new(&program).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "9990", "{}", out.status);

    // In a task the stack is smaller and ends before the count of calls does:
    // that must be reported, not crash
    let text = include_str!("baseline/deep-recursion-task.nw");
    std::fs::write(scratch.join("task.nw"), text).unwrap();
    let made = run(&["--fast", "task.nw"]);
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
    let program = scratch.join(format!("task{}", std::env::consts::EXE_SUFFIX));
    let out = Command::new(&program).output().unwrap();
    assert_eq!(out.status.code(), Some(1), "{}", out.status);
    assert!(String::from_utf8_lossy(&out.stderr).contains("error: stack overflow"));

    // A mistake is told, and no program or work folder is left
    let wrong = "function main() as Void\n    var x as Int = \"a\";\nend\n";
    std::fs::write(scratch.join("bad.nw"), wrong).unwrap();
    let failed = run(&["bad.nw"]);
    assert_eq!(failed.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&failed.stderr).starts_with("bad.nw:2:"));
    assert!(!scratch.join(format!("bad{}", std::env::consts::EXE_SUFFIX)).exists());
    // The reports are those of "nawa", to the letter
    let mistakes = include_str!("mistakes.txt").replace("\r\n", "\n");
    let mut wrong: Vec<String> = mistakes.split("\n---\n").map(String::from).collect();
    wrong.push("function main() as Void\n    var x = (1 + ;\nend\n".into());
    wrong.push("function main() as Void\n\tvar x as Int = \"a\";\nend\n".into());
    wrong.push("\u{feff}function main() as Void\r\n    var x as Int = \"a\";\r\nend\r\n".into());
    for text in &wrong {
        std::fs::write(scratch.join("wrong.nw"), text).unwrap();
        let by_nawa = Command::new(nawa).arg("wrong.nw").current_dir(&scratch).output().unwrap();
        let by_nawac = run(&["--fast", "wrong.nw"]);
        assert!(!by_nawa.status.success(), "{text}");
        assert_eq!(by_nawac.status.code(), by_nawa.status.code(), "{text}");
        assert_eq!(by_nawac.stdout, by_nawa.stdout, "{text}");
        assert_eq!(
            what_is_said(&String::from_utf8_lossy(&by_nawac.stderr).replace("\r\n", "\n")),
            what_is_said(&String::from_utf8_lossy(&by_nawa.stderr).replace("\r\n", "\n")),
            "{text}"
        );
    }

    for entry in std::fs::read_dir(&scratch).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        assert!(!name.ends_with(".nawac"), "{name} was left");
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
