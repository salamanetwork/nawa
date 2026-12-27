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
fn same(name: &str, body: &str) -> String {
    same_program(name, &format!("function main() as Void\n{body}\nend\n"))
}

// Builds a program of functions and compares it with the VM
fn same_program(name: &str, program: &str) -> String {
    let source = format!("{IMPORTS}{program}");
    let (text, files) = ir(&source).unwrap_or_else(|e| panic!("{name}: {e}"));
    let (printed, report) = in_vm(&source, &files);
    if !have_clang() {
        return report;
    }
    let ending = if cfg!(windows) { ".exe" } else { "" };
    let program = std::env::temp_dir()
        .join(format!("nawa-test-{}-{name}{ending}", std::process::id()));
    link::program(&text, &program).unwrap();
    // Once as usual, and once collecting at every allocation
    for stress in [false, true] {
        let mut command = Command::new(&program);
        if stress {
            command.env("NAWA_GC_STRESS", "1");
        }
        let ran = command.output().unwrap();
        assert_eq!(String::from_utf8_lossy(&ran.stdout), printed, "{name} {stress}");
        assert_eq!(String::from_utf8_lossy(&ran.stderr), report, "{name} {stress}");
        assert_eq!(ran.status.code(), Some(i32::from(!report.is_empty())), "{name} {stress}");
    }
    let _ = std::fs::remove_file(&program);
    report
}

fn same_to_the_end(name: &str, body: &str) {
    assert_eq!(same(name, body), "", "{name}");
}

#[test]
fn an_empty_main_builds_and_runs() {
    same_to_the_end("empty", "");
}

#[test]
fn numbers_print_as_in_the_vm() {
    same_to_the_end("numbers", r#"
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
fn conditions_and_loops_as_in_the_vm() {
    same_to_the_end("control", r#"
  var total = 0;
  for i in 1..10 do
    if i % 3 == 0 then
      continue;
    else if i == 8 then
      break;
    else
      total += i;
    end
  end
  echo! total;
  for i in 0..<3 do
    for j in i..2 do
      echo! i * 10 + j;
    end
  end
  for i in 5..1 do
    echo! "never";
  end
  var n = 0;
  while n < 5 and not (n == 3) do
    n += 1;
  end
  echo! n;
  while true do
    n += 1;
    if n > 10 or n == 7 then
      break;
    end
  end
  echo! n;
  var zero = 0;
  echo! zero != 0 and 1 / zero > 0;
  echo! zero == 0 or 1 / zero > 0;
  for k in 0..<6 do
    var points = match k
      case 0 => 100;
      case 1, 2 => 50;
      case 3..4 when total > 0 => 10;
      else => -1;
    end;
    echo! points;
  end
  var late as Int;
  if total > 3 then
    late = 1;
  end
  echo! late;"#);
}

#[test]
fn a_loop_forgets_what_it_declares_without_a_value() {
    let report = same("forgets", r#"
  for i in 0..1 do
    var x as Int;
    if i == 0 then
      x = 7;
    end
    echo! x;
  end"#);
    assert!(report.contains("variable has no value yet"), "{report}");
}

#[test]
fn functions_and_recursion_as_in_the_vm() {
    let report = same_program("functions", r#"
class Util
  public
    static function twice(n as Int) as Int
      return n * 2;
    end
  end
end

function add(a as Int, b as Int = 10) as Int
  return a + b;
end

function fib(n as Int) as Int
  if n < 2 then
    return n;
  end
  return fib(n - 1) + fib(n - 2);
end

function even(n as Int) as Bool
  if n == 0 then
    return true;
  end
  return odd(n - 1);
end

function odd(n as Int) as Bool
  if n == 0 then
    return false;
  end
  return even(n - 1);
end

function first of T(a as T, b as T) as T
  return a;
end

function show(x as Float, flag as Bool) as Void
  if not flag then
    return;
  end
  echo! x;
end

function deep(n as Int) as Int
  if n == 0 then
    return 0;
  end
  return 1 + deep(n - 1);
end

function main() as Void
  echo! add(1);
  echo! add(b = 2, a = 3);
  echo! fib(20);
  echo! even(10);
  echo! first(1.5, 2.0);
  echo! first(true, false);
  echo! Util.twice(21);
  show(2.5, true);
  show(3.5, false);
  echo! deep(9990);
end
"#);
    assert_eq!(report, "");
}

#[test]
fn an_error_in_a_call_names_the_calls() {
    let cases = [
        ("inside", "function half(n as Int) as Int\n  return 10 / n;\nend\n\
          function outer(n as Int) as Int\n  var m = n - 1;\n  return half(m) + 1;\nend\n\
          function main() as Void\n  echo! outer(2);\n  echo! outer(1);\nend\n"),
        ("endless", "function again(n as Int) as Int\n  return again(n + 1);\nend\n\
          function main() as Void\n  echo! \"go\";\n  echo! again(0);\nend\n"),
        ("static", "class Util\n  public\n    static function add(n as Int) as Int\n      \
          return n + 9223372036854775807;\n    end\n  end\nend\n\
          function main() as Void\n  echo! Util.add(1);\nend\n"),
        ("generic", "function top of T(a as T) as T\n  var z = 0;\n  echo! 1 / z;\n  return a;\nend\n\
          function main() as Void\n  echo! top(1);\nend\n"),
    ];
    for (name, program) in cases {
        let report = same_program(name, program);
        // A long list of calls is cut short before it gets to "main"
        let wanted = if name == "endless" { "  ... and " } else { "  at main (t.nw:" };
        assert!(report.contains(wanted), "{name}: {report}");
    }
}

#[test]
fn contracts_and_sized_types_as_in_the_vm() {
    let report = same_program("contracts", r#"
function half(n as Int = 10) as Int
  requires n % 2 == 0
  ensures result * 2 == old(n)

  return n / 2;
end

function sum(a as Byte, b as Word) as Short
  var total as Short = a + b;
  return total;
end

function main() as Void
  var bit as Bit = 1;
  var by as Byte = 250;
  var short as Short = -32768;
  var word as Word = 65535;
  var i32 as Int32 = -2147483648;
  var u32 as UnsignedInteger32 = 4294967295;
  var u as UnsignedInteger = 5;
  var long as Long = 7;
  var small as Float32 = 0.1;
  by += 5;
  echo! bit + by + short + word;
  echo! i32 + u32 + long;
  echo! u * u;
  echo! small;
  echo! small * 3.0;
  echo! half();
  echo! half(8);
  echo! sum(by, 100);
  assert by == 255;
  assert small != 0.1;
  assert half(2) == 1;
end
"#);
    assert_eq!(report, "");
}

#[test]
fn a_broken_contract_or_range_is_reported_as_by_the_vm() {
    let cases = [
        ("requires", "function f(n as Int) as Int\n  requires n > 0\n\n  return n;\nend\n\
          function main() as Void\n  echo! f(1);\n  echo! f(0);\nend\n"),
        ("ensures", "function f(n as Int) as Int\n  ensures result > old(n)\n\n  return n;\nend\n\
          function main() as Void\n  echo! f(1);\nend\n"),
        ("assert", "function main() as Void\n  assert 1 > 2;\nend\n"),
        ("equalint", "function main() as Void\n  var a = -2;\n  assert a == 3;\nend\n"),
        ("equalfloat", "function main() as Void\n  var a = 2.0;\n  assert a == 0.5;\nend\n"),
        ("equalbool", "function main() as Void\n  var a = true;\n  assert a == false;\nend\n"),
        ("equalunsigned", "function main() as Void\n  var a as UnsignedInteger = 1;\n  \
          var b as UnsignedInteger = 2;\n  assert a == b;\nend\n"),
        ("bit", "function main() as Void\n  var a as Bit = 1;\n  a += 1;\nend\n"),
        ("byte", "function main() as Void\n  var a as Byte = 200;\n  a += 100;\nend\n"),
        ("short", "function main() as Void\n  var n = 40000;\n  var a as Short = n;\nend\n"),
        ("word", "function f(w as Word) as Void\nend\n\
          function main() as Void\n  var n = -1;\n  f(n);\nend\n"),
        ("int32", "function f(n as Int) as Int32\n  return n;\nend\n\
          function main() as Void\n  echo! f(3000000000);\nend\n"),
        ("uint32", "function main() as Void\n  var n = -5;\n  var a as UnsignedInteger32 = n;\nend\n"),
        ("float32", "function main() as Void\n  var n = 1000000000000000000000000000000000000000.0;\n  \
          var a as Float32 = n;\nend\n"),
    ];
    for (name, program) in cases {
        let report = same_program(name, program);
        assert!(!report.is_empty(), "{name} should fail");
    }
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
        // Counting past the largest Int is an error, in both
        ("rangemax", "for i in 9223372036854775806..9223372036854775807 do\n  echo! i;\n  end"),
        ("novalue", "var x as Int;\n  echo! x;"),
    ];
    for (name, body) in cases {
        same(name, &format!("  echo! \"before\";\n  {big}\n  {body}\n  echo! \"after\";"));
    }
}

#[test]
fn what_is_not_built_yet_is_refused_with_its_line() {
    let source =
        "import Nawa.IO;\nfunction main() as Void\n  var s = function(x as Int) => x;\nend";
    let error = ir(source).unwrap_err();
    assert!(error.starts_with("line 3: not supported by 'nawa build' yet: "), "{error}");
}

#[test]
fn texts_are_made_compared_and_collected() {
    same_program("texts", r#"
function shout(a as String) as String
  return a + "!";
end

// A reference held by every frame of a deep recursion
function join(n as Int) as String
  if n == 0 then return ""; end
  var mine = "${n},";
  var rest = join(n - 1);
  return mine + rest;
end

function main() as Void
  var s = "x";
  s += "y";
  const C = "نوى";
  var u as UnsignedInteger64 = 9;
  echo! "${s} ${1} ${2.0} ${true} ${u} " + C;
  echo! shout(shout(s));
  echo! s == "xy";
  echo! s != "xy";
  echo! "abc" < "abd";
  echo! "b" >= "c";
  echo! join(60);
  var kept = shout("kept");
  var long = "";
  for i in 0..<300 do
    long += "${i % 10}";
    var lost = shout(long) + shout("temporary ${i}");
    if i % 100 == 99 then echo! lost; end
  end
  echo! long;
  assert kept == "kept!";
  var later as String;
  later = shout("set");
  echo! later;
  assert s + "z" == "no";
end
"#);
}

#[test]
fn a_text_with_no_value_is_reported() {
    let report = same("unset", "  var s as String;\n  echo! s;");
    assert!(report.contains("no value"), "{report}");
}

#[test]
fn chars_and_text_methods() {
    same_program("chars", r#"
import Nawa.Math;
function main() as Void
  var s = "Nawa لغة";
  var c = s[0];
  echo! "${s.length} ${s[5]} ${s[0..<4]} ${s[5..7]} ${c}";
  echo! c;
  for x in s do echo! x.code(); end
  for x in "" do echo! x; end
  echo! s.contains("aw") == s.startsWith("Na");
  echo! s.endsWith("x");
  echo! "-".repeat(3) + "  x  ".trim() + "7".padLeft(3, '0') + "|" + "7".padRight(3) + "|";
  echo! s.replace("a", "@").toUpper() + " " + "MiXed".toLower();
  echo! "${'5'.isDigit()} ${'x'.isDigit()} ${"لا".length > 0}";
  echo! "${c.isLetter()} ${c < 'z'} ${c == 'N'} ${String(c) + String(5)}";
  var a as AnsiCharacter = 'a';
  var w as WideCharacter = 'ل';
  var short as ShortString = "short";
  var ansi as AnsiString = "ansi";
  var back as String = short;
  echo! "${a} ${w} ${back} ${ansi}";
  echo! 2.5.toFixed(3);
  echo! "${Math.abs(-3)} ${Math.abs(-2.5)} ${Math.min(3, 9)} ${Math.max(1.5, 2.0)}";
  echo! Math.sqrt(2.0);
  echo! Math.approxEqual(0.1 + 0.2, 0.3);
  assert c == 'M';
end
"#.trim_start());
}

#[test]
fn text_errors_are_the_vms() {
    let cases = [
        ("at", "var s = \"ab\"; echo! s[2];"),
        ("below", "var s = \"ab\"; var i = -1; echo! s[i];"),
        ("cut", "echo! \"ab\"[1..5];"),
        ("repeat", "echo! \"ab\".repeat(-1);"),
        ("huge", "echo! \"ab\".repeat(100000000);"),
        ("replace", "echo! \"ab\".replace(\"\", \"x\");"),
        ("fixed", "echo! 1.5.toFixed(99);"),
        ("ansichar", "var c as AnsiCharacter = 'ل'; echo! c;"),
        ("ansitext", "var t as AnsiString = \"لغة\"; echo! t;"),
        ("shorttext", "var t as ShortString = \"a\".repeat(256); echo! t;"),
    ];
    for (name, body) in cases {
        let report = same(name, body);
        assert!(report.contains("error"), "{name}: {report}");
    }
}

#[test]
fn classes_records_statics_and_null() {
    same_program("classes", r#"
record Point(x as Int, y as Int = 2) end
record Box(name as String, at as Point?, n as Int?) end
record Mix(f as Float, b as Bool, c as Char, u as UnsignedInteger64, w as Float?, t as String?) end

class Counter
  private
    var value as Int = 0;
    var next as Counter? = null;
  end

  public
    static var made as Int = 0;
    static var last as String? = null;
    const LIMIT = 10;

    function Counter(start as Int = 0) as Self
      self.value = start;
      Counter.made += 1;
    end

    function add(step as Int = 1) as Void
      requires step > 0
      ensures self.value == old(self.value) + step
      self.value += step;
    end

    function current() as Int
      return self.value;
    end

    function link(other as Counter) as Void
      self.next = other;
    end

    function chain() as Int
      return self.value + (self.next?.chain() ?? 0);
    end

    static function keep(text as String) as Void
      Counter.last = text;
    end
end
end

function find(x as Int) as Int?
  if x > 0 then return x; end
  return null;
end

function main() as Void
  var a = new Counter();
  a.add();
  a.add(5);
  var b = new Counter(10);
  b.link(a);
  echo! "${a.current()} ${b.chain()} ${Counter.made} ${Counter.LIMIT}";
  var p = new Point(1);
  var q = new Point(1, 2);
  echo! p;
  echo! "${p == q} ${p != new Point(2)}";
  var box = new Box("n", p, null);
  echo! box;
  echo! new Box("m${1}", null, 3);
  assert box == new Box("n", q, null);
  echo! box == new Box("n", null, null);
  echo! box.at?.x ?? 0;
  echo! new Mix(1.5, true, 'ل', 9, null, "t");
  echo! new Mix(2.0, false, 'a', 0, 0.5, null);
  var m = find(3);
  var none = find(0);
  echo! "${m ?? 5} ${none ?? 5} ${none == null} ${m == 3} ${m != none}";
  if m != null then echo! m + 1; end
  echo! "${"abc".indexOf("b") ?? -1} ${"abc".indexOf("x") ?? -1} ${Char.from(65) ?? '?'} ${Char.from(-1) ?? '?'}";
  echo! "${Int(" 12 ") ?? 0} ${Int("x") ?? 0} ${Float("2.5") ?? 0.0} ${Float("inf") ?? 0.5}";
  var same = a;
  echo! "${same == a} ${a == b}";
  Counter.keep("kept ${1}");
  echo! Counter.last ?? "-";
  assert box.n == 4;
end
"#);
}

#[test]
fn objects_live_as_long_as_something_holds_them() {
    same_program("graph", r#"
class Node
  public
    var name as String = "";
    var next as Node? = null;
    var other as Node? = null;
    static var root as Node? = null;

    function Node(name as String) as Self
      self.name = name;
    end

    function tie(next as Node, other as Node) as Void
      self.next = next;
      self.other = other;
    end

    static function plant() as Void
      var a = new Node("root ${1}");
      var b = new Node("leaf ${2}");
      a.tie(b, a); // A cycle
      b.tie(a, b);
      Node.root = a;
    end
end
end

function build(n as Int) as Node
  var node = new Node("n${n}");
  if n > 0 then
    var left = build(n - 1);
    var right = build(n - 1);
    node.tie(left, right);
  end
  return node;
end

function main() as Void
  Node.plant();
  var tree = build(6);
  for i in 0..<200 do
    var lost = build(2);
    if i % 50 == 0 then echo! "${lost.name} ${lost.next?.name ?? "-"}"; end
  end
  echo! "${tree.name} ${tree.next?.next?.name ?? "-"} ${tree.other?.name ?? "-"}";
  echo! "${Node.root?.name ?? "-"} ${Node.root?.next?.name ?? "-"} ${Node.root?.next?.next?.other?.name ?? "-"}";
end
"#);
}

#[test]
fn errors_inside_classes_are_the_vms() {
    let program = r#"
class A
  private
    var n as Int = 0;
  end
  public
    function check(by as Int) as Void
      requires by > 0
      self.n += 100 / (by - 1);
    end
    static function go(by as Int) as Void
      var a = new A();
      a.check(by);
    end
end
end

function main() as Void
  A.go(BY);
end
"#;
    for (name, by) in [("contract", "0"), ("divide", "1")] {
        let report = same_program(name, &program.replace("BY", by));
        assert!(report.contains("check"), "{report}");
    }
}

#[test]
fn classes_not_built_yet_are_refused() {
    let cases = [
        ("class A public var n as Int; function A() as Self if true then self.n = 1; end end end end \
          function main() as Void var a = new A(); end", "a field that gets its value later"),
    ];
    for (source, what) in cases {
        let error = ir(&format!("{IMPORTS}{source}")).unwrap_err();
        assert!(error.contains(what), "{error}");
    }
}

#[test]
fn inheritance_interfaces_invariants_and_enums() {
    same_program("family", r#"
enum Color as String
  define Red as "red";
  define Green as "green";
end
interface Speaker
  function speak() as String;
end
open class Animal implements Speaker
  invariant self.legs >= 0
  public
    var legs as Int = 4;
    open function speak() as String return "..."; end
    function twice() as String return self.speak() + self.speak(); end
    function lose(n as Int) as Void
      self.put(self.legs - n);
    end
    function put(n as Int) as Void
      self.legs = n;
    end
  end
end
class Dog inherits Animal
  private
    var name as String = "rex";
  end
  public
    override function speak() as String return "woof " + self.name; end
    function fetch() as String return "stick"; end
  end
end
class Robot implements Speaker
  public
    function speak() as String return "beep"; end
  end
end

function say(s as Speaker) as String return s.speak(); end

function main() as Void
  var all as Array of Speaker;
  var a as Animal = new Dog();
  var plain = new Animal();
  var none as Animal? = null;
  for s in 0..<3 do
    echo! "${say(a)} ${say(plain)} ${say(new Robot())}";
  end
  echo! a.twice();
  echo! "${a is Dog} ${plain is Dog} ${a is Speaker}";
  if a is Dog then echo! a.fetch(); end
  var again as Animal = plain;
  echo! "${again == plain} ${a == plain}";
  var c = Color.Green;
  echo! c;
  echo! "${c == Color.Red} ${Color.from("red") ?? Color.Green} ${Color.from("x") == null}";
  echo! match c case Color.Red => "r"; case Color.Green => "g"; end;
  a.lose(1);
  echo! a.legs;
  a.lose(9);
end
"#.replace("  var all as Array of Speaker;\n", "").as_str());
}

#[test]
fn a_child_of_a_record_like_class_is_printed_and_checked() {
    let report = same_program("broken", r#"
open class Tank
  invariant self.level <= 10
  public
    var level as Int = 0;
    function fill(n as Int) as Void self.level += n; end
  end
end
class Small inherits Tank
  invariant self.level <= 5
end
function main() as Void
  var t as Tank = new Small();
  t.fill(4);
  t.fill(4);
end
"#);
    assert!(report.contains("invariant"), "{report}");
}

#[test]
fn arrays_maps_and_tuples() {
    same_program(
        "collections",
        r#"
record Point(x as Int, y as Int);
function main() as Void
  var a = [3, 1, 2];
  a.add(5);
  a.sort();
  var last = a.removeAt(3);
  var shared = a;
  shared.add(4);
  echo! "${a} ${last} ${a.length} ${a.contains(2)} ${a[0..1]} ${a[0..<1]}";
  a[0] = 9;
  for n in a do
    a.add(n); // "for" walks a copy
  end
  echo! a;
  echo! "${[[1], [2, 3]]} ${[true, false]} ${['b', 'a']} ${[2.5, 0.0 - 1.0]}";
  var points = [new Point(1, 2)];
  echo! "${points} ${points.contains(new Point(1, 2))} ${points.contains(new Point(2, 1))}";
  var maybe as Array of Int? = [1, null, 3];
  echo! "${maybe} ${maybe.contains(null)} ${maybe[1] == null} ${maybe[2] ?? 0}";
  var names as Array of String? = ["a", null];
  echo! names;
  var stock as Map of (String, Int) = ["router": 3, "switch": 7];
  stock["cable"] = 1;
  stock["router"] = 4;
  echo! "${stock} ${stock["router"] ?? 0} ${stock["x"] == null} ${stock.has("cable")}";
  echo! "${stock.remove("router")} ${stock.remove("router")} ${stock.keys()} ${stock.values()}";
  stock["router"] = 1;
  echo! "${stock} ${stock["cable"] ?? 0} ${stock.length}";
  var flags as Map of (Char, Bool) = ['x': true];
  var none as Map of (Int, Int) = [:];
  var empty as Array of String = [];
  echo! "${flags} ${none} ${empty} ${none.length + empty.length}";
  var (name, age) = ("Ahmed", 40);
  var pair = ("x", 2, [true]);
  var (s, n, l) = pair;
  echo! "${name} ${age} ${pair} ${s} ${n} ${l}";
  var parts = "a,b,,c".split(",");
  echo! "${parts} ${parts.join("-")} ${"".split(",")}";
  echo! a;
  echo! stock;
  echo! pair;
end
"#,
    );
}

#[test]
fn sets_and_string_builders() {
    same_program(
        "sets",
        r#"
import Nawa.Text;
function main() as Void
  var a = new Set of String();
  a.add("router");
  a.add("switch");
  var b = new Set of String();
  b.add("switch");
  b.add("cable");
  echo! "${a.add("router")} ${a.length} ${a.items()} ${a.contains("switch")}";
  echo! "${a.except(b).items()} ${a.intersect(b).items()} ${a.union(b).items()}";
  var numbers = new Set of Int();
  for i in 0..<50 do
    numbers.add(i % 7);
  end
  echo! numbers.items();
  var builder = new StringBuilder();
  for i in 1..3 do
    builder.add(i);
    builder.add(2.5);
    builder.add('x');
    builder.add(true);
    builder.add(null);
    var one = [i];
    builder.add(one);
    builder.addLine(";");
  end
  echo! builder.toString();
end
"#,
    );
}

#[test]
fn collection_errors_match_the_vm() {
    for (name, body) in [
        ("index", "var a = [1, 2];\n  echo! a[2];"),
        ("negative", "var a = [1, 2];\n  a[0 - 1] = 5;"),
        ("removeat", "var a = [1];\n  a.removeAt(3);"),
        ("slice", "var a = [1];\n  echo! a[0..3];"),
        ("split", "echo! \"a\".split(\"\");"),
    ] {
        let report = same_program(name, &format!("function main() as Void\n  {body}\nend\n"));
        assert!(!report.is_empty(), "{name}");
    }
}

// Every kind of reference inside every collection, while the collector runs
// at each allocation
#[test]
fn collections_keep_what_they_hold() {
    same_program(
        "held",
        r#"
record Item(name as String, tags as Array of String);
class Node
  public
    var next as Node? = null;
    var friends as Array of Node = [];
    function loop() as Void
      self.friends.add(self);
      self.next = self;
    end
  end
end
function main() as Void
  var items as Map of (String, Item) = [:];
  var rows as Array of Array of String = [];
  for i in 0..<200 do
    var tags = ["t${i}", "u${i}"];
    items["k${i % 20}"] = new Item("item ${i}", tags);
    rows.add("a${i},b${i}".split(","));
    if i % 3 == 0 then
      rows.removeAt(0);
    end
    var n = new Node();
    n.loop();
  end
  var seven = items["k7"];
  echo! "${items.length} ${rows.length} ${rows[0]}";
  if seven != null then echo! seven; end
  echo! "${items.keys().join(" ")}";
  var t = ("s" + "1", [("s" + "2", 3)]);
  var x = "s" + "3";
  echo! "${t} ${x}";
end
"#,
    );
}

#[test]
fn decimals_are_exact_and_round_as_in_the_vm() {
    same_program("decimals", r#"
import Nawa.Decimal;
record Line(price as Decimal, count as Int);
class Till
  public
    var total as Decimal = 0.00d;
    static var sales as Decimal = 1.5d;
    function add(line as Line) as Void
      self.total = self.total + line.price * line.count;
    end
end end
function main() as Void
  var a = 0.1d + 0.2d;
  echo! "${a} ${19.99d * 3d} ${10.00d / 4d} ${1d / 3d} ${7.5d % 2d} ${-a} ${a == 0.3d}";
  echo! "${a < 1d} ${a >= 1d} ${a != 1d} ${2 * a} ${a + 2} ${5d == 5} ${2.675d.round(2)}";
  echo! "${1.2d.toFixed(3)} ${(0.0d - 4.50d).abs()} ${Int(9.99d)} ${Float(a)} ${Decimal(7)}";
  var bad = Decimal("x");
  var good = Decimal(" 12.50 ");
  echo! "${bad == null} ${good ?? 0d} ${good == 12.5d}";
  var t = new Till();
  for i in 1..200 do
    t.add(new Line(0.05d, i));
  end
  var line = new Line(2.50d, 2);
  echo! "${t.total} ${Till.sales} ${line} ${line == new Line(2.5d, 2)}";
  var list = [2d, 1.5d, -1d];
  list.sort();
  echo! "${list} ${list.contains(1.50d)}";
  echo! a;
  echo! list;
end
"#);
}

#[test]
fn decimal_errors_are_the_vms() {
    for (name, body) in [
        ("zero", "echo! 1d / 0d;"),
        ("rest", "echo! 1d % 0d;"),
        ("over", "var x = 99999999999999999999999999999999999999d;\n  echo! x + x;"),
        ("places", "echo! 1d.round(40);"),
    ] {
        let program = format!("import Nawa.Decimal;\nfunction main() as Void\n  {body}\nend\n");
        let report = same_program(name, &program);
        assert!(!report.is_empty(), "{name}");
    }
}
