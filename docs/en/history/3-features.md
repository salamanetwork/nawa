# Feature catalogue: everything, and every way to write it

> **Archived:** a historical record that is not updated and may describe old behaviour. Current documents are in the [index](../INDEX.md). English counterpart of [the Arabic original](../../ar/3-features.md).

This chapter is ordered by the question "I want to do this, how many ways are there?". Detailed rules are in the language guide.
Every example here was run by `cargo test`, and the output under it is the real output.

## 1. Declaring a variable or a value

| Form | When |
|---|---|
| `var x = 5;` | the type is clear from the value (type inference) |
| `var x as Float = 5.0;` | you want the type written, or the value is not enough |
| `const LIMIT = 10;` | a fixed value |
| `var (a, b) = (1, "x");` | unpacking a tuple into two variables |
| `type Price = Int;` | another name (alias) for a type |

```nawa
import Nawa.IO;

type Price = Int;
const LIMIT = 10;

var count = 3;
var total as Float = 2.5;
var (name, age) = ("Ahmed", 40);
var cost as Price = LIMIT * count;
echo! "${count} ${total} ${name} ${age} ${cost}";
```

```text
3 2.5 Ahmed 40 30
```

## 2. Strings

| Form | When |
|---|---|
| `"hello ${name}"` | interpolation: the cleanest way to join values |
| `"a" + b` | simple joining |
| `"""..."""` | text over several lines |
| `r"C:\new"` | raw text: `\` stays as it is |
| `StringBuilder` (`import Nawa.Text;`) | building a large text in a loop (faster) |

```nawa
import Nawa.IO;
import Nawa.Text;

var name = "Nawa";
echo! "hello ${name}";
echo! "hello " + name;
echo! r"C:\new\file";
echo! """
    line one
      line two
    """;
var made = new StringBuilder();
for i in 1..3 do
    made.add(i);
end
echo! made.toString();
echo! "${name[0]} ${name[1..2]} ${name[^1]} ${name.length}";
```

```text
hello Nawa
hello Nawa
C:\new\file
line one
  line two
123
N aw a 4
```

## 3. Conditions

| Form | When |
|---|---|
| `if / else if / else` | statements chosen by a condition |
| `match` as an expression | you want a **value** per case |
| `match` as a statement (`case ... then`) | you want **statements** per case |
| `??` | a fallback value for `null` |

```nawa
import Nawa.IO;

var score = 75;
if score > 90 then
    echo! "A";
else if score > 60 then
    echo! "B";
else
    echo! "C";
end

var grade = match score
    case 100 => "full";
    case 0, 1 => "almost nothing";
    case 50..99 when score % 5 == 0 => "passed, round";
    case 50..99 => "passed";
    else => "failed";
end;
echo! grade;

match score
    case < 0, > 100 then echo! "impossible";
    case >= 50 and < 80 then echo! "middle";
    else echo! "other";
end
```

```text
B
passed, round
middle
```

## 4. Loops

| Form | Counts |
|---|---|
| `for i in 1..3` | 1 to 3 (inclusive) |
| `for i in 0..<3` | 0 to 2 |
| `for i in 10..1 step -4` | with a step, downwards |
| `for c in 'a'..'c'` | characters |
| `for x in array` / `for c in text` | items or characters |
| `for key, value in map` | the pair together |
| `for x in channel` | until the channel is closed |
| `while condition do` | when the count is unknown |

```nawa
import Nawa.IO;

var out = "";
for i in 1..3 do out += "${i} "; end
for i in 0..<3 do out += "${i} "; end
for i in 10..1 step -4 do out += "${i} "; end
for c in 'a'..'c' do out += "${c} "; end
for x in [7, 8] do out += "${x} "; end
echo! out;
for key, value in ["pen": 3, "book": 20] do
    echo! "${key}=${value}";
end
var n = 0;
while n < 100 do
    n += 1;
    if n % 2 != 0 then continue; end
    if n > 5 then break; end
end
echo! n;
```

```text
1 2 3 0 1 2 10 6 2 a b c 7 8 
pen=3
book=20
6
```

## 5. Functions

| Form | When |
|---|---|
| `function f(a as Int) as Int` | the ordinary form |
| a default `b as Int = 1` | an optional parameter |
| `f(b = 2, a = 1)` | named arguments, for clarity |
| `params n as Array of Int` | any number of arguments (`f(..list)` for a ready list) |
| without types `function add(a, b)` | a small function working on several types |
| `of T` / `of T as Comparable` | a generic with a named type and a constraint |
| `function(x as Int) => x * 2` | a lambda: a function as a value |
| a function inside a function | a local helper that sees the outer variables |
| `x \|> f(y)` and `compose(f, g)` | chaining operations |
| `extend String ... end` | adding a method to an existing type |

```nawa
import Nawa.IO;

function greet(name as String, greeting as String = "hi") as String
    return "${greeting} ${name}";
end

function total(params numbers as Array of Int) as Int
    return numbers.reduce(0, function(a, b) => a + b);
end

function add(a, b)
    return a + b;
end

function biggest of T as Comparable(a as T, b as T) as T
    if a > b then
        return a;
    end
    return b;
end

function twice(x as Int) as Int
    return x * 2;
end

extend String
    function shout() as String
        return self.toUpper() + "!";
    end
end

echo! greet("Ahmed");
echo! greet(greeting = "hello", name = "Sara");
echo! total(1, 2, 3);
echo! total(..[4, 5]);
echo! add(1, 2);
echo! add("a", "b");
echo! biggest(3, 9);
var triple = function(x as Int) => x * 3;
echo! triple(4);
echo! 5 |> twice;
var both = compose(twice, triple);
echo! both(2);
function scaled(x as Int) as Int
    var factor = 10;
    function times() as Int
        return x * factor;
    end
    return times();
end
echo! scaled(3);
echo! "nawa".shout();
```

```text
hi Ahmed
hello Sara
6
9
3
ab
9
12
10
12
30
NAWA!
```

## 6. Declaring a data type

The most important comparison in the language:

| Type | Compared by | Fields change? | Inheritance | Use it when |
|---|---|---|---|---|
| `class` | reference (identity) | yes, through `self` | yes | an object with state and behaviour |
| `record` | value | no | no | fixed data (a result, a row) |
| `struct` | value | yes, for that variable only | no | a small value changed without affecting others |
| `enum` | value | no | no | a choice among fixed cases |
| `enum` with data | value | no | no | each case has its own data |
| `Tuple` | value | no | no | a few values together without a name |
| `static class` | — | static only | no | functions grouped under a name |
| `new class(...)` | reference | yes | implements an interface | a one-off object written in place |

```nawa
import Nawa.IO;

class Counter
    private
        var value as Int = 0;
    end
    public
        function add() as Void
            self.value += 1;
        end
        function current() as Int
            return self.value;
        end
    end
end

class Rect(width as Int, height as Int = 1)
end

record Point(x as Int, y as Int);
struct Spot(x as Int, y as Int);

enum Color
    define Red;
    define Green;
end

enum Shape
    define Circle(radius as Float);
    define Square(side as Float);
end

var counter = new Counter();
counter.add();
echo! counter.current();
echo! new Rect(3).width;
echo! new Point(1, 2) == new Point(1, 2);
var a = new Spot(1, 1);
var b = a;
b.x = 9;
echo! "${a} ${b}";
echo! Color.Green;
var shape = Shape.Circle(2.0);
match shape
    case Circle(r) then echo! "circle ${r}";
    case Square(s) then echo! "square ${s}";
end
```

```text
1
3
true
Spot(x: 1, y: 1) Spot(x: 9, y: 1)
Color.Green()
circle 2.0
```

## 7. Working with null

An ordinary type **does not accept** `null`. You write `T?`.

| Form | Meaning |
|---|---|
| `if x != null then` | afterwards `x` has type `T` (narrowing) |
| `x ?? y` | if `null`, take `y` |
| `x?.member` | read only if not `null` |
| `Int("12") ?? 0` | converting text to a number without errors |

```nawa
import Nawa.IO;

function show(name as String?) as String
    if name != null then
        return "name of ${name.length}";
    end
    return "no name";
end

var empty as String? = null;
echo! show(empty);
echo! show("Nawa");
echo! empty ?? "default";
echo! empty?.length ?? -1;
echo! Int("12") ?? 0;
```

```text
no name
name of 4
default
-1
12
```

## 8. Errors: four different tools

| Tool | Use it when | If it happens |
|---|---|---|
| `throws` + `try/catch` | an **expected** error the caller can handle | caught by `catch` |
| `Result of T` | you want the outcome **as a value**, to store or chain | `Ok` or `Err` |
| `T?` | "no result", without details | `null` |
| contracts and `assert` | **a mistake in the code** | the program stops; no `catch` |

```nawa
import Nawa.IO;

function half(n as Int) as Int throws
    if n % 2 != 0 then
        throw new Error("${n} is odd");
    end
    return n / 2;
end

function work() as Void
    defer echo! "done";
    try
        echo! half(8);
        echo! half(7);
    catch e as Error
        echo! e.message;
    end
end

work();
var kept as Result of Int = try half(10);
match kept
    case Ok(value) then echo! value;
    case Err(error) then echo! error.message;
end
echo! kept.getOr(0);
```

```text
4
7 is odd
done
5
5
```

## 9. Contracts (the identity of NAWA)

| Word | Checked |
|---|---|
| `requires` | before the function: the caller's responsibility |
| `ensures` | after the function: the function's responsibility (`result` and `old(x)`) |
| `invariant` | on the object after construction and at every call from outside |
| `assert` | anywhere |

```nawa
import Nawa.IO;

class Account
    invariant self.balance >= 0

    private
        var balance as Int = 0;
    end

    public
        function deposit(value as Int) as Int
            requires value > 0
            ensures result == old(self.balance) + value

            self.balance += value;
            return self.balance;
        end
    end
end

var account = new Account();
echo! account.deposit(50);
echo! account.deposit(-1);
```

```error
'requires' contract failed
```

## 10. Collections

| Type | Written | Use it when |
|---|---|---|
| `Array of T` | `[1, 2]` or `[1..5]` | items of one type, in order |
| `List` | `[1, "two"]` with `as List` | mixed types |
| `Map of (K, V)` | `["a": 1]`, and `[:]` when empty | lookup by key |
| `Set of T` | `new Set of String()` | no duplicates |
| `Tuple` | `(1, "a")` | a fixed number of values |

```nawa
import Nawa.IO;

var numbers = [3, 1, 2];
numbers.add(4);
numbers.sort();
echo! numbers;
echo! numbers.filter(function(n) => n > 1).map(function(n) => n * 10);
echo! [0, ..numbers];
echo! "${numbers[^1]} ${numbers[0..<2]}";
var mixed as List = [1, "two", [true]];
echo! mixed;
var stock as Map of (String, Int) = [:];
stock["pen"] = 3;
echo! stock["pen"] ?? 0;
var seen = new Set of String();
seen.add("a");
seen.add("a");
echo! seen.length;
```

```text
[1, 2, 3, 4]
[20, 30, 40]
[0, 1, 2, 3, 4]
4 [1, 2]
[1, two, [true]]
3
1
```

## 11. Object-oriented programming

| Feature | Written |
|---|---|
| inheritance | `open class A`, then `class B inherits A` and `override` |
| interface | `interface I` and `implements I, J` (methods may have bodies and contracts) |
| abstract | `abstract class` and `abstract function` |
| property | `property name as String private set;` or `get` / `set` |
| visibility | `private`, `protected`, `public` |
| generic class | `class Stack of T` |

```nawa
import Nawa.IO;

interface Named
    function name() as String;
    function hello() as String
        return "hello ${self.name()}";
    end
end

abstract class Animal implements Named
    public
        abstract function name() as String;
        abstract function sound() as String;
    end
end

class Dog inherits Animal
    public
        override function name() as String
            return "dog";
        end
        override function sound() as String
            return "woof";
        end
    end
end

class Stack of T
    private
        var items as Array of T = [];
    end
    public
        property size as Int
            get
                return self.items.length;
            end
        end
        function push(item as T) as Void
            self.items.add(item);
        end
    end
end

var pet as Animal = new Dog();
echo! "${pet.hello()}: ${pet.sound()}";
var stack = new Stack of Int();
stack.push(1);
echo! stack.size;
```

```text
hello dog: woof
1
```

## 12. Concurrency (green threads)

| Form | When |
|---|---|
| `spawn f(x)` then `wait()` | independent work with a result |
| `Channel of T` | tasks sending to each other |

Important: this **organizes** work on one core. It does not run it in parallel.

```nawa
import Nawa.IO;

function produce(out as Channel of Int)
    for i in 1..3 do
        out.send(i * i);
    end
    out.close();
end

function square(x as Int) as Int
    return x * x;
end

var task = spawn square(6);
echo! task.wait();
var numbers = new Channel of Int();
spawn produce(numbers);
for n in numbers do
    echo! n;
end
```

```text
36
1
4
9
```

## 13. Macros and JSON

A `macro` is expanded at compile time (`echo!` itself is one). `implements Serializable` writes `toJson` and `fromJson` for you.

```nawa
import Nawa.IO;
import Nawa.Json;

macro swap!(a as Expr, b as Expr)
    var temp = a;
    a = b;
    b = temp;
end

record Port(number as Int, name as String) implements Serializable;

var x = 1;
var y = 2;
swap! x, y;
echo! "${x} ${y}";
echo! new Port(22, "ssh").toJson().write();
```

```text
2 1
{"number":22,"name":"ssh"}
```

## 14. Ways of running a program

| Command | Result | When |
|---|---|---|
| `nawa file.nw` | runs at once on the VM | while writing |
| `nawa test file.nw` | runs the `test` blocks | to make sure |
| `nawa` | REPL | trying a line |
| `nawa build file.nw -o app` | native program (compiler written in Rust, at that time) | delivery |
| `nawac file.nw -o app` | native program (compiler written in NAWA) | the same output, from the self-written compiler |
| `nawac --fast file.nw` | faster compile, slower program | while trying native |

## 15. What did not exist (so that you do not look for it)

| Thing | Instead, at that time |
|---|---|
| function overloading | defaults, a function without types, or different names |
| `if` as an expression | `match` |
| loop `invariant` | `assert` inside the loop |
| generic interfaces | planned |
| networking (TCP/HTTP) and CSV | planned |
| external libraries and a package manager | none |
| parallel execution on several cores | green threads only |
