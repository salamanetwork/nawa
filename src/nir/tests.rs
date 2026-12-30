use super::*;
use super::{print, verify};

// total(prices): the example of docs/en/NIR.md
fn total() -> Module {
    let mut f = Function::new("total", &[Type::Array(Box::new(Type::I64))], Type::I64);
    let prices = f.params[0];
    let sum = f.local("sum", Type::I64);
    let i = f.local("i", Type::I64);
    let (start, head, body, done) = (BlockId(0), f.block(), f.block(), f.block());

    let length = f.value(start, Type::I64, Op::Len(prices), 2);
    let zero = f.value(start, Type::I64, Op::Const(Const::Int(0)), 2);
    let some = f.value(start, Type::Bool, Op::Compare(CmpOp::Gt, length, zero), 2);
    f.effect(start, Op::Check(Check::Require, some), 2);
    f.effect(start, Op::Store(sum, zero), 3);
    f.effect(start, Op::Store(i, zero), 4);
    f.end(start, Terminator::Jump(head));

    let at = f.value(head, Type::I64, Op::Load(i), 4);
    let count = f.value(head, Type::I64, Op::Len(prices), 4);
    let more = f.value(head, Type::Bool, Op::Compare(CmpOp::Lt, at, count), 4);
    f.end(head, Terminator::Branch(more, body, done));

    let price = f.value(body, Type::I64, Op::Index(prices, at), 4);
    let so_far = f.value(body, Type::I64, Op::Load(sum), 5);
    let next = f.value(body, Type::I64, Op::Binary(BinOp::Add, so_far, price), 5);
    f.effect(body, Op::Store(sum, next), 5);
    let one = f.value(body, Type::I64, Op::Const(Const::Int(1)), 4);
    let after = f.value(body, Type::I64, Op::Binary(BinOp::Add, at, one), 4);
    f.effect(body, Op::Store(i, after), 4);
    f.end(body, Terminator::Jump(head));

    let result = f.value(done, Type::I64, Op::Load(sum), 7);
    f.end(done, Terminator::Return(Some(result)));
    Module { functions: vec![f], ..Module::default() }
}

#[test]
fn a_good_function_passes_and_prints() {
    let m = total();
    verify::module(&m).unwrap();
    let text = print::module(&m);
    for line in [
        "fn total(%0: array i64) -> i64",
        "  locals $sum: i64, $i: i64",
        "  %3 = gt.i64 %1, %2",
        "  require %3",
        "  branch %6 ? b2 : b3",
        "  %7 = index %0, %4",
        "  %9 = add.i64 %8, %7",
        "  store $sum, %9",
        "  ret %12",
    ] {
        assert!(text.lines().any(|l| l == line), "missing '{line}' in:\n{text}");
    }
}

// Each change breaks one rule
#[test]
fn a_wrong_function_is_refused() {
    let cases: [(&str, fn(&mut Function)); 9] = [
        ("has no end", |f| f.blocks[1].end = None),
        ("which is not there", |f| f.blocks[0].end = Some(Terminator::Jump(BlockId(9)))),
        ("is made twice", |f| {
            let again = f.blocks[1].code[0].clone();
            f.blocks[2].code.push(again);
        }),
        ("used before it is made", |f| f.blocks[0].end = Some(Terminator::Return(Some(Reg(7))))),
        ("$sum is read before", |f| { f.blocks[0].code.remove(4); }),
        ("but the result is f64", |f| f.regs[2] = Type::F64),
        ("is i64, not bool", |f| {
            f.blocks[1].end = Some(Terminator::Branch(Reg(4), BlockId(2), BlockId(3)));
        }),
        ("ret does not match", |f| f.returns = Type::Void),
        ("has no length", |f| f.regs[0] = Type::I64),
    ];
    for (message, damage) in cases {
        let mut m = total();
        damage(&mut m.functions[0]);
        let error = verify::module(&m).expect_err(message);
        assert!(error.contains(message), "{message}: {error}");
    }
}

// Objects, calls, optional values and errors
#[test]
fn calls_fields_and_errors_are_checked() {
    let mut m = Module::default();
    m.classes.push(Class {
        name: "Problem".into(),
        fields: vec![("message".into(), Type::Str)],
        methods: Vec::new(),
        parent: None,
        record: false,
        invariants: false,
        interfaces: Vec::new(),
    });
    let mut risky = Function::new("risky", &[], Type::I64);
    let value = risky.value(BlockId(0), Type::I64, Op::Const(Const::Int(1)), 1);
    risky.end(BlockId(0), Terminator::Return(Some(value)));

    let mut f = Function::new("main", &[], Type::Opt(Box::new(Type::Str)));
    let (ok, failed) = (f.block(), f.block());
    let got = f.register(Type::I64);
    f.end(BlockId(0), Terminator::Invoke {
        result: Some(got), callee: Callee::Function(0), args: Vec::new(), ok, error: failed,
    });
    let empty = f.value(ok, Type::Opt(Box::new(Type::Str)), Op::Const(Const::Null(Type::Str)), 2);
    f.end(ok, Terminator::Return(Some(empty)));
    let error = f.value(failed, Type::Obj(0), Op::Caught, 3);
    let message = f.value(failed, Type::Str, Op::GetField(error, 0), 3);
    let wrapped = f.value(failed, Type::Opt(Box::new(Type::Str)), Op::Wrap(message), 3);
    f.end(failed, Terminator::Return(Some(wrapped)));
    m.functions = vec![risky, f];
    verify::module(&m).unwrap();
    assert!(print::module(&m).contains("%0 = invoke risky() -> ok b1, error b2"));

    // The result of a call that threw is not there
    let lost = m.functions[1].value(failed, Type::Str, Op::ToString(got), 4);
    let _ = lost;
    let error = verify::module(&m).unwrap_err();
    assert!(error.contains("used before it is made"), "{error}");
}

// ---------- lowering ----------
fn parsed(source: &str) -> crate::ast::Program {
    let source = format!("import Nawa.IO; {source}");
    let tokens = crate::lexer::Lexer::new(&source).tokenize().unwrap();
    let tree = crate::parser::Parser::new(tokens).parse_program().unwrap();
    crate::loader::load("test.nw", &source, &|_| Err("no files".into()), &mut Vec::new())
        .unwrap_or(tree)
}

// Runs the program. What it does must be the next line of this test's file in
// "expected", which the compiler that walked the tree wrote before it went
fn run(source: &str) -> Result<String, String> {
    thread_local!(static SEEN: std::cell::Cell<usize> = Default::default());
    let code = crate::compiler::compile(&parsed(source));
    let result = code.and_then(|code| {
        let mut out = Vec::new();
        crate::vm::run(&code, &[], &mut "".as_bytes(), &mut out)?;
        String::from_utf8(out).map_err(|e| e.to_string())
    });
    let test = std::thread::current().name().unwrap().rsplit("::").next().unwrap().to_string();
    let path = format!("{}/src/nir/expected/{test}.txt", env!("CARGO_MANIFEST_DIR"));
    let expected = std::fs::read_to_string(&path).unwrap();
    let number = SEEN.with(|seen| seen.replace(seen.get() + 1));
    let shown: String = format!("{result:?}").chars().take(300).collect();
    assert_eq!(Some(shown.as_str()), expected.lines().nth(number), "{source}");
    result
}

const NUMBERS: &str = "
    const LIMIT = 30;
    function fib(n as Int) as Int
        if n < 2 then return n; end
        return fib(n - 1) + fib(n - 2);
    end
    function primes(limit as Int = LIMIT) as Int
        var count = 0;
        var n = 1;
        while true do
            n += 1;
            if n > limit then break; end
            var prime = true;
            for d in 2..<n do
                if n % d == 0 and d > 1 then prime = false; break; end
            end
            if not prime then continue; end
            count += 1;
        end
        return count;
    end
    function mix(a as Int, b as Int, c as Int) as Int return a * 100 + b * 10 + c; end
    function say(n as Int) as Int
        echo! n;
        return n;
    end
    function total(price as Decimal, count as Int) as Decimal
        var sum = 0d;
        for i in 1..count do sum += price * i; end
        return sum;
    end
    function main(args as Array of String) as Void
        var t = 0;
        for i in 1..3 do
            for j in 1..3 do
                if j == 3 or i == 3 then continue; end
                t += i * j;
            end
        end
        echo! t;
        echo! fib(15);
        echo! primes();
        echo! primes(limit = 100);
        echo! mix(c = say(3), a = say(1), b = say(2));
        echo! total(2.50d, 4);
        echo! \"half ${7 / 2} and ${7.0 / 2.0}, ${'x'} ${true and false}\";
        say(9);
    end";

#[test]
fn numbers_loops_and_functions_go_through_nir() {
    // Constants, named arguments, short circuits
    let out = run(NUMBERS).unwrap();
    assert!(out.starts_with("9\n610\n10\n25\n3\n1\n2\n123\n25.00\n"), "{out}");
    let text = crate::compiler::nir_text(&parsed(NUMBERS)).unwrap();
    for name in ["fib", "primes", "mix", "say", "total", "main"] {
        assert!(text.contains(&format!("fn {name}(")), "{name} was not lowered:\n{text}");
    }
}

#[test]
fn errors_are_the_same_through_nir() {
    for body in [
        "function main() as Void var a = 1; var b = 0; echo! a / b; end",
        "function main() as Void var a = 9223372036854775807; a += 1; end",
        "function main() as Void for i in 9223372036854775806..9223372036854775807 do echo! i; end end",
        "function f(n as Int) as Int if n > 0 then return n; end end function main() as Void echo! f(0); end",
        "function f(n as Int) as Int return f(n + 1); end function main() as Void echo! f(0); end",
    ] {
        assert!(run(body).is_err(), "{body}");
    }
}

#[test]
fn contracts_and_asserts_go_through_nir() {
    let shared = "
        function grow(n as Int, by as Int) as Int
            requires by > 0
            ensures result == old(n) + by
            ensures old(n + 1) <= n
            n += by;
            return n;
        end
        function broken(n as Int) as Int
            ensures result > n
            if n > 0 then return n; end
            return n + 1;
        end
        function nothing(n as Int) as Void
            ensures n > 0
            if n == 5 then return; end
        end";
    let good = format!("{shared} function main() as Void echo! grow(1, 2); nothing(5); \
                        echo! broken(0); assert 1 + 1 == 2; assert true; end");
    assert_eq!(run(&good).unwrap(), "3\n1\n");
    for body in ["grow(1, 0);", "broken(1);", "nothing(0);", "assert 1 == 2;", "assert 1 > 2;"] {
        let source = format!("{shared} function main() as Void {body} end");
        assert!(run(&source).is_err(), "{body}");
    }
    let text = crate::compiler::nir_text(&parsed(&good)).unwrap();
    for name in ["grow", "broken", "nothing", "main"] {
        assert!(text.contains(&format!("fn {name}(")), "{name} was not lowered:\n{text}");
    }
}

#[test]
fn strings_and_collections_go_through_nir() {
    let source = "
        function words(text as String) as Array of String => text.split(\" \");
        function count(items as Array of String) as Map of (String, Int)
            var found as Map of (String, Int) = [:];
            for item in items do
                var seen = found[item];
                if seen != null then found[item] = seen + 1; else found[item] = 1; end
            end
            return found;
        end
        function pair(n as Int) as Tuple of (Int, String)
            return (n, \"n=${n}\");
        end
        function first(items as Array of Int) as Int?
            if items.length == 0 then return null; end
            return items[0];
        end
        function main() as Void
            var all = words(\"b a b c a b\");
            var found = count(all);
            for key in found.keys() do echo! \"${key}:${found[key] ?? 0}\"; end
            echo! all.join(\"+\").toUpper();
            echo! all[1..<3].join(\"\");
            var numbers as Array of Int = [];
            echo! first(numbers) ?? -1;
            numbers.add(3); numbers.add(1); numbers.add(2);
            numbers.sort();
            numbers[0] += 10;
            echo! first(numbers) ?? -1;
            var head = first(numbers);
            if head != null then echo! head * 2; end
            echo! numbers.contains(3);
            var (n, label) = pair(7);
            echo! label;
            echo! pair(8)[1];
            var text = \"héllo\";
            echo! text.length + (text.indexOf(\"l\") ?? 0);
            echo! text[1];
            echo! text[1..3];
            echo! \"${text.padLeft(8, '*')}|${text.padRight(7)}|\";
            for c in \"ab\" do echo! c; end
            var mixed as List = [1, \"two\", null];
            for item in mixed do echo! item; end
            echo! mixed.length;
            var parsed = Int(\"42\");
            if parsed != null then echo! parsed + 1; end
            echo! Int(\"x\") == null;
            var grid = [[1, 2], [3, 4]];
            grid[1][0] = 9;
            echo! grid[1][0] + grid[0].length;
            var ages = [\"a\": 1];
            ages[\"b\"] = 2;
            echo! ages.length;
            echo! ages.has(\"b\");
            const limit = 2;
            echo! numbers[limit];
        end";
    let source = source.replace(" => text.split(\" \");", "\n return text.split(\" \"); end");
    run(&source).unwrap();
    let text = crate::compiler::nir_text(&parsed(&source)).unwrap();
    for name in ["words", "count", "pair", "first", "main"] {
        assert!(text.contains(&format!("fn {name}(")), "{name} was not lowered:\n{text}");
    }
    for body in [
        "var a = [1]; echo! a[3];",
        "var a = [1]; a[-1] = 2;",
        "var s = \"ab\"; echo! s[0..5];",
    ] {
        assert!(run(&format!("function main() as Void {body} end")).is_err(), "{body}");
    }
}

#[test]
fn classes_go_through_nir() {
    let source = "
        enum Color as Int
            define Red as 1;
            define Green as 2;
        end
        open class Animal
            private
                var name as String = \"?\";
                var steps as Int = 0;
            end
            public
                static var born as Int = 0;
                function Animal(name as String) as Self
                    self.name = name;
                    Animal.born += 1;
                end
                open function sound() as String
                    return \"...\";
                end
                function walk(n as Int = 1) as Int
                    requires n > 0
                    ensures self.steps == old(self.steps) + n
                    self.steps += n;
                    return self.steps;
                end
                function greet() as String
                    return \"${self.name} says ${self.sound()}\";
                end
                static function count() as Int
                    return Animal.born;
                end
            end
        end
        class Dog inherits Animal
            public
                var friend as Dog?;
                function Dog(name as String) as Self
                    super(name);
                end
                override function sound() as String
                    return \"woof\";
                end
                function meet(other as Dog?) as Void
                    self.friend = other;
                end
                function old_sound() as String
                    return super.sound();
                end
            end
        end
        record Point(x as Int, y as Int);
        function speak(a as Animal) as String
            return a.greet();
        end
        function main() as Void
            var d = new Dog(\"Rex\");
            echo! speak(d);
            echo! d.walk();
            echo! d.walk(n = 4);
            echo! d.old_sound();
            d.meet(null);
            echo! d.friend?.sound() ?? \"none\";
            d.meet(new Dog(\"Max\"));
            echo! d.friend?.greet() ?? \"none\";
            var all as Array of Animal = [d, new Animal(\"It\")];
            for a in all do echo! a.greet(); end
            echo! Animal.count() + Animal.born;
            var p = new Point(1, 2);
            echo! \"${p} ${p == new Point(1, 2)} ${p.x + p.y}\";
            var c = Color.Green;
            echo! c == Color.Red;
            echo! c;
        end";
    run(source).unwrap();
    let text = crate::compiler::nir_text(&parsed(source)).unwrap();
    for name in ["Animal", "Animal.walk", "Animal.greet", "Animal.count", "Dog", "Dog.sound",
                 "Dog.old_sound", "Point", "speak", "main"] {
        assert!(text.contains(&format!("fn {name}(")), "{name} was not lowered:\n{text}");
    }
}

#[test]
fn match_interfaces_and_is_go_through_nir() {
    let source = "
        interface Shape
            function area() as Int;
            function name(prefix as String) as String;
        end
        class Square implements Shape
            private
                var side as Int;
            end
            public
                function Square(side as Int) as Self
                    self.side = side;
                end
                function area() as Int
                    return self.side * self.side;
                end
                function name(prefix as String) as String
                    return prefix + \"square\";
                end
                function corners() as Int
                    return 4;
                end
            end
        end
        function show(s as Shape) as String
            if s is Square then
                var label = s.name(\"a \");
                return \"${label} ${s.corners()} ${s.area()}\";
            end
            return s.name(\"?\");
        end
        function kind(v as Any) as String
            if v is Int then return \"int ${v + 1}\"; end
            if v is String then return \"text ${v.length}\"; end
            if v is Shape then return \"shape ${v.area()}\"; end
            return \"other\";
        end
        function grade(score as Int, bonus as Bool) as String
            return match score
                case 100 => \"full\";
                case 0, 1 => \"almost nothing\";
                case 45..49 when bonus => \"passed with bonus\";
                case 50..99 => \"passed\";
                else => \"failed\";
            end;
        end
        function maybe(n as Int) as Int?
            var found = match n
                case 1 => null;
                case 2 => 20;
                else => n;
            end;
            return found;
        end
        function main() as Void
            var s as Shape = new Square(3);
            echo! show(s);
            echo! s.area();
            echo! kind(4);
            echo! kind(\"ab\");
            echo! kind(s);
            echo! kind(true);
            for n in [100, 1, 47, 70, 10] do echo! grade(n, true); end
            echo! grade(47, false);
            echo! maybe(1) ?? -1;
            echo! maybe(2) ?? -1;
            var things as List = [1, \"x\", 2];
            var total = 0;
            for t in things do
                if t is Int then total += t; end
            end
            echo! total;
        end";
    run(source).unwrap();
    let text = crate::compiler::nir_text(&parsed(source)).unwrap();
    for name in ["show", "kind", "grade", "maybe", "main"] {
        assert!(text.contains(&format!("fn {name}(")), "{name} was not lowered:\n{text}");
    }
}

#[test]
fn errors_and_invariants_go_through_nir() {
    let source = "
        class Low inherits Error
            public
                function Low(text as String) as Self
                    super(text);
                end
            end
        end
        open class Base
            public
                var n as Int = 0;
                function spoil() as Void
                    self.n = -1;
                end
                function fail() as Void throws Low
                    self.n = -5;
                    throw new Low(\"base\");
                end
            end
        end
        class Child inherits Base
            invariant self.n >= 0
            public
                function Child() as Self
                    super();
                end
            end
        end
        function take(n as Int) as Int throws
            if n == 0 then throw new Low(\"zero\"); end
            if n < 0 then throw new Error(\"negative\"); end
            return n * 2;
        end
        function twice(n as Int) as Int throws
            return take(n) + take(n);
        end
        function safe(n as Int) as String
            var total = 100;
            try
                try
                    total += take(1) + twice(n);
                catch e as Low
                    return \"low: ${e.message} ${total}\";
                end
                if n > 5 then throw new Low(\"direct\"); end
            catch e as Low
                return \"outer: ${e.message}\";
            catch e as Error
                return \"error: ${e.message} ${total}\";
            end
            return \"fine ${total}\";
        end
        function leak() as Void throws
            twice(0);
        end
        function main() as Void
            echo! safe(2);
            echo! safe(0);
            echo! safe(-1);
            echo! safe(9);
            var i = 0;
            while i < 3 do
                i += 1;
                try
                    if i == 2 then continue; end
                    echo! take(i);
                catch e as Error
                    echo! e.message;
                end
            end
        end";
    run(source).unwrap();
    let text = crate::compiler::nir_text(&parsed(source)).unwrap();
    for name in ["take", "twice", "safe", "leak", "main", "Base.spoil", "Base.fail",
                 "Child.invariant"] {
        assert!(text.contains(&format!("fn {name}(")), "{name} was not lowered:\n{text}");
    }
    // Errors that nothing catches, and an inherited method that breaks the object
    for body in [
        "function main() as Void throws leak(); end",
        "function main() as Void var c = new Child(); c.spoil(); end",
        "function main() as Void throws var c = new Child(); c.fail(); end",
    ] {
        let error = run(&source.replace("function main() as Void\n", "function unused() as Void\n")
            .replace("function leak() as Void throws", &format!("{body} function leak() as Void throws")));
        assert!(error.is_err(), "{body}");
    }
}

#[test]
fn function_values_and_generics_go_through_nir() {
    let source = "
        extend Array of T
            function firstOr(other as T) as T
                if self.length == 0 then return other; end
                return self[0];
            end
            function count(wanted as T) as Int
                var n = 0;
                for x in self do
                    if x == wanted then n += 1; end
                end
                return n;
            end
        end
        extend String
            function twice() as String
                return self + self;
            end
        end
        function last of T(items as Array of T) as T
            return items[items.length - 1];
        end
        function pairUp of (A, B)(a as A, b as B) as String
            return \"${1}\";
        end
        function depth of T(value as T, n as Int) as Int
            if n == 0 then return 0; end
            return depth(value, n - 1) + 1;
        end
        function apply(f as function(Int) as Int, n as Int) as Int
            return f(n);
        end
        function double(n as Int) as Int
            return n * 2;
        end
        function adder(by as Int) as function(Int) as Int
            return function(x as Int) => x + by;
        end
        function main() as Void
            var numbers = [3, 1, 3];
            var words = [\"a\", \"b\"];
            var none as Array of Int = [];
            echo! last(numbers) + numbers.firstOr(0) + none.firstOr(7);
            echo! last(words) + words.firstOr(\"z\").twice();
            echo! numbers.count(3) + words.count(\"b\");
            echo! depth(true, 3) + depth(\"s\", 2);
            echo! apply(double, 5);
            echo! apply(adder(10), 5);
            var factor = 3;
            var times = function(x as Int) => x * factor;
            factor = 100;
            echo! times(4) + apply(times, 1);
            var log = function(text as String) as Void
                var line = \"> \" + text;
                echo! line;
            end;
            log(\"done\");
            var bad = function(x as Int) => x / 0;
            echo! apply(bad, 1);
        end";
    let source = source.replace("pairUp of (A, B)(a as A, b as B)", "unused(a as Int, b as Int)");
    let error = run(&source).unwrap_err();
    assert!(error.contains("division by zero"), "{error}");
    let text = crate::compiler::nir_text(&parsed(&source)).unwrap();
    for name in ["apply", "double", "adder", "main", "last<i64>", "last<str>", "depth<bool>",
                 "Array.firstOr<i64>", "Array.count<str>", "String.twice"] {
        assert!(text.contains(&format!("fn {name}(")), "{name} was not lowered:\n{text}");
    }
}

#[test]
fn conversions_go_through_nir() {
    let source = "import Nawa.Types.*;
        enum Color as String
            define Red as \"r\";
            define Green as \"g\";
        end
        function pick(text as String) as String
            return match Color.from(text) == null
                case true => \"none\";
                case false => \"some\";
            end;
        end
        function main() as Void
            echo! pick(\"g\");
            echo! pick(\"z\");
            var n = 200;
            var b as Byte = Byte(n);
            var big as UnsignedInteger64 = 5;
            echo! b + 1;
            echo! big;
            var c = Char.from(65);
            if c != null then echo! c; end
            echo! Byte(n + n);
        end";
    let error = run(source).unwrap_err();
    assert!(error.contains("Byte"), "{error}");
    let text = crate::compiler::nir_text(&parsed(source)).unwrap();
    for name in ["pick", "main"] {
        assert!(text.contains(&format!("fn {name}(")), "{name} was not lowered:\n{text}");
    }
}

#[test]
fn copies_and_function_values_in_hard_places() {
    let source = "
        class Counter
            private
                var step as Int = 0;
            end
            public
                function Counter(step as Int) as Self
                    self.step = step;
                end
                function stepper() as function(Int) as Int
                    return function(n as Int) => n + self.step;
                end
            end
        end
        extend Array of T
            function firstWhere(wanted as function(T) as Bool) as T?
                for x in self do
                    if wanted(x) then return x; end
                end
                return null;
            end
            function has(value as T) as Bool
                return self.firstWhere(function(x as T) => x == value) != null;
            end
        end
        function nest of T(value as T, n as Int) as Int
            if n == 0 then return 0; end
            return nest([value], n - 1) + 1;
        end
        function check of T(value as T) as T throws Error
            throw new Error(\"no ${value}\");
        end
        function main() as Void
            var c = new Counter(5);
            var s = c.stepper();
            echo! s(1);
            echo! [1, 2].has(2);
            echo! [\"a\"].has(\"b\");
            echo! nest(1, 300);
            var outer = function(a as Int) => function(b as Int) => a * b;
            echo! outer(6)(7);
            try
                echo! check(3);
            catch e as Error
                echo! e.message;
            end
        end";
    run(source).unwrap();
}

#[test]
fn the_script_and_test_blocks_run() {
    let source = "
        class A
            public
                static var made as Int = 2;
        end
        end
        function main() as Void
            echo! A.made;
        end
        test \"adds\"
            assert A.made + 1 == 3;
        end";
    let code = crate::compiler::compile(&parsed(source)).unwrap();
    let mut out = Vec::new();
    crate::vm::run(&code, &[], &mut "".as_bytes(), &mut out).unwrap();
    assert_eq!(out, b"2\n");
    crate::vm::run_test(&code, code.tests[0].1, &mut "".as_bytes(), &mut out).unwrap();
}
