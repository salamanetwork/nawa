# NAWA language guide

[English](GUIDE.md) | [العربية](../ar/GUIDE.md)

A tour of the language by example. Every example is a complete program: save it as `x.nw` and run
`nawa x.nw` (installation: [Getting started](GETTING-STARTED.md)). The text block under an example
is its exact output, and `python3 tools/check_docs.py` compares them. For the precise rules see the
[language reference](REFERENCE.md).

Long lines can be broken almost anywhere: see the [style guide](NAWA-STYLE-GUIDE.md).

## Contents

1. [Getting started](#1-getting-started)
2. [Variables and types](#2-variables-and-types)
3. [Conditions and loops](#3-conditions-and-loops)
4. [Functions](#4-functions)
5. [Null safety](#5-null-safety)
6. [Classes](#6-classes)
7. [Contracts](#7-contracts)
8. [Inheritance and interfaces](#8-inheritance-and-interfaces)
9. [enum and match](#9-enum-and-match)
10. [record and struct](#10-record)
11. [Collections](#11-collections)
12. [Any and is](#12-any-and-is)
13. [Generics](#13-generics)
14. [Functions as values](#14-functions-as-values)
15. [Errors](#15-errors)
16. [extend](#16-extend)
17. [Macros](#17-macros)
18. [Standard library](#18-standard-library)
19. [Programs in several files](#19-programs-in-several-files)
20. [Tests](#20-tests)
21. [Commands](#21-commands)
22. [Strings](#22-strings)
23. [Numbers and Decimal](#23-numbers-and-decimal)
24. [Other types](#24-other-types)
25. [Tasks and channels](#25-tasks-and-channels)
26. [Current limits](#26-current-limits)
27. [Systems features](#27-systems-features)

## 1. Getting started

A program starts at `main`. `echo!` prints a line and comes from `Nawa.IO`.

```nawa
import Nawa.IO;

function main(args as Array of String) as Void
    echo! "Hello";
end
```

```text
Hello
```

## 2. Variables and types

The type is inferred from the value, or written with `as`. The basic types are `Int`, `Float`,
`Bool`, `Char` and `String`. A `const` never changes. `${...}` puts a value inside a string.

```nawa
import Nawa.IO;

const LIMIT = 10;

function main(args as Array of String) as Void
    var count = 3;
    var price as Float = 2.5;
    count += LIMIT;
    echo! "count ${count}, price ${price}";
    echo! Int("42") ?? 0;
    echo! Int("abc") ?? -1;
    echo! "total: " + String(count * 2);
end
```

```text
count 13, price 2.5
42
-1
total: 26
```

`Int(...)` and `Float(...)` return `null` when the string is not a number.

## 3. Conditions and loops

Comparison and logic: `== != < <= > >=`, `and`, `or`, `not`. `1..3` includes 3; `0..<3` does not.

```nawa
import Nawa.IO;

function main(args as Array of String) as Void
    for i in 1..3 do
        if i == 1 then
            echo! "one";
        else if i == 2 then
            echo! "two";
        else
            echo! "more";
        end
    end

    var n = 0;
    while true do
        n += 1;
        if n < 3 then
            continue;
        end
        break;
    end
    echo! n;
end
```

```text
one
two
more
3
```

### Ranges as arrays, steps and characters

`[1..5]` is an array from 1 to 5, and `[1..<5]` leaves 5 out. `step` sets the step; a negative one
counts down. Without it `10..1` is empty. Ranges work with characters and in `match` too.

```nawa
import Nawa.IO;

echo! [1..5];
echo! [0, 1..<4, 9];
echo! ['a'..'e' step 2];
for i in 10..1 step -4 do
    echo! i;
end
var c = 'q';
echo! match c
    case 'a'..'z' => "lower";
    else => "other";
end;
```

```text
[1, 2, 3, 4, 5]
[0, 1, 2, 3, 9]
[a, c, e]
10
6
2
lower
```

A step of 0 is a runtime error.

**Note:** `else if` is one chain with one `end` when both words are **on the same line**. An `if` on
a new line after `else` is an ordinary `if` inside the `else`, with its own `end`:

```nawa
import Nawa.IO;

var n = 0;
if n > 0 then
    echo! "positive";
else
    if n < 0 then
        echo! "negative";
    end
    echo! "not positive";
end
```

```text
not positive
```

## 4. Functions

A parameter can have a default value, and an argument can be passed by name.

```nawa
import Nawa.IO;

function greet(name as String, greeting as String = "Hello") as String
    return "${greeting} ${name}";
end

function main(args as Array of String) as Void
    echo! greet("Ahmed");
    echo! greet(name = "Salama", greeting = "Good morning");
end
```

```text
Hello Ahmed
Good morning Salama
```

## 5. Null safety

A plain type does not accept `null`; `T?` does, and must be checked before use. `??` gives another
value, and `?.` uses the value only when it is not `null`.

```nawa
import Nawa.IO;

function hello(name as String?) as String
    if name == null then
        return "hello, stranger";
    end
    return "hello, " + name;
end

function main(args as Array of String) as Void
    var nothing as String? = null;
    echo! hello(nothing);
    echo! hello("Nawa");
    echo! nothing ?? "empty";
    echo! nothing?.length ?? 0;
end
```

```text
hello, stranger
hello, Nawa
empty
0
```

The check narrows the type of local variables and parameters only. Put a field in a variable first.

## 6. Classes

Fields are changed through `self` only. The constructor is a function named after the class whose
return type is `Self`.

```nawa
import Nawa.IO;

class Counter
    private
        var value as Int = 0;
    end

    public
        static var made as Int = 0;

        function Counter() as Self
            Counter.made += 1;
        end

        function add(step as Int = 1) as Void
            self.value += step;
        end

        function current() as Int
            return self.value;
        end

        static function howMany() as Int
            return Counter.made;
        end
    end
end

function main(args as Array of String) as Void
    var a = new Counter();
    a.add();
    a.add(5);
    var b = new Counter();
    echo! a.current();
    echo! b.current();
    echo! Counter.howMany();
end
```

```text
6
0
2
```

## 7. Contracts

- `requires`: must hold before the function runs.
- `ensures`: must hold when it returns normally. `result` is the returned value and `old(x)` is the
  value of `x` on entry.
- `invariant`: a condition on the object, checked after construction and after every call from
  outside, even when the call leaves with an error.

A broken contract stops the program. `catch` does not catch it: it means the code is wrong.

```nawa
import Nawa.IO;

class Account
    invariant self.balance >= 0

    private
        var balance as Int = 0;
    end

    public
        function deposit(value as Int) as Void
            requires value > 0
            ensures self.balance == old(self.balance) + value

            self.balance += value;
        end

        function withdraw(value as Int) as Int
            ensures result >= 0

            self.balance -= value;
            return self.balance;
        end
    end
end

function main(args as Array of String) as Void
    var account = new Account();
    account.deposit(100);
    echo! account.withdraw(30);
    account.deposit(-5);
end
```

```error
'requires' contract failed
```

## 8. Inheritance and interfaces

Classes and methods are closed unless written `open`, and replacing a method is written `override`.
A class inherits from one class and `implements` any number of interfaces.

```nawa
import Nawa.IO;

interface Speaker
    function speak() as String;
end

open class Animal implements Speaker
    public
        open function speak() as String
            return "...";
        end
    end
end

class Dog inherits Animal
    public
        override function speak() as String
            return "woof " + super.speak();
        end
    end
end

function main(args as Array of String) as Void
    var animals as Array of Speaker = [new Animal(), new Dog()];
    for a in animals do
        echo! a.speak();
    end
end
```

```text
...
woof ...
```

### Interface inheritance and default bodies

An interface can inherit other interfaces, and a function in it can have a body. A class that does
not write the function gets that body; one that does uses its own. The body sees only the
interface's functions.

```nawa
import Nawa.IO;

interface Named
    function name() as String;
    function hello() as String
        return "hello ${self.name()}";
    end
end

interface Priced
    function total(count as Int) as Int
        requires count > 0;
end

interface Product inherits Named, Priced
end

class Pen implements Product
    public
        function name() as String
            return "pen";
        end
        function total(count as Int) as Int
            return 3 * count;
        end
    end
end

function main(args as Array of String) as Void
    var pen as Product = new Pen();
    echo! pen.hello();
    echo! pen.total(4);
end
```

```text
hello pen
12
```

- `requires` and `ensures` written in an interface bind **every** class that implements it.
- When two interfaces give the same function two bodies, you must write it yourself.

### abstract

`new` cannot be used on an `abstract class`. An `abstract` function has no body, and every child
that can be created must write it with `override`.

```nawa
import Nawa.IO;

abstract class Shape
    public
        abstract function area() as Int;
        function describe() as String
            return "area ${self.area()}";
        end
    end
end

class Square inherits Shape
    public
        override function area() as Int
            return 16;
        end
    end
end

function main(args as Array of String) as Void
    var shape as Shape = new Square();
    echo! shape.describe();
end
```

```text
area 16
```

## 9. enum and match

`match` can be an expression with a value. It takes values, ranges, several values and a `when`
guard. It must cover every case, with `else` or with all values of the `enum`.

```nawa
import Nawa.IO;

enum Level as String
    define Low as "low";
    define High as "high";
end

function grade(score as Int, bonus as Bool) as String
    return match score
        case 100 => "full";
        case 0, 1 => "almost nothing";
        case 45..49 when bonus => "passed with bonus";
        case 50..99 => "passed";
        else => "failed";
    end;
end

function main(args as Array of String) as Void
    echo! grade(100, false);
    echo! grade(47, true);
    echo! grade(47, false);

    var level = Level.High;
    var priority = match level
        case Level.Low => 1;
        case Level.High => 10;
    end;
    echo! "${level}: ${priority}";
end
```

```text
full
passed with bonus
failed
high: 10
```

`Name.from(value)` turns a value into a member of the `enum`, or `null` when there is none.

```nawa
import Nawa.IO;

enum Kind as String
    define In as "in";
    define Out as "out";
end

function main(args as Array of String) as Void
    echo! Kind.from("out") ?? Kind.In;
    echo! Kind.from("up") == null;
end
```

```text
out
true
```

### enum cases with data

An `enum` without `as` can carry data in its cases. Each case is a fixed value, like a `record`,
created as `Shape.Circle(2.0)`.

```nawa
import Nawa.IO;

enum Shape
    define Circle(radius as Float);
    define Rect(width as Float, height as Float);
    define Empty;

    function area() as Float
        return match self
            case Circle(r) => 3.0 * r * r;
            case Rect(w, h) => w * h;
            case Empty => 0.0;
        end;
    end
end

function main() as Void
    for shape in [Shape.Circle(1.0), Shape.Rect(2.0, 3.0), Shape.Empty] do
        match shape
            case Rect(w, _) when w > 1.0 then
                echo! "wide: ${shape.area()}";
            case Circle(radius) then
                echo! "circle ${radius}";
            else
                echo! shape;
        end
    end
end
```

```text
circle 1.0
wide: 6.0
Shape.Empty()
```

- `match` is also a statement: each `case ... then` is followed by any number of statements, and the
  whole ends with `end`.
- `case Circle(r)` binds the data to names in order; `_` skips one.
- A case that binds data stands alone, without `,`.
- Cover all cases or write `else`. Listing all is better: a new case then shows every place to update.
- It can be generic: `enum Tree of T`. When no value decides `T` (as in `Tree.Leaf`), write the type.

### property and protected

A `property` looks like a field from outside and has `get` and `set` inside. `field` is the value
the property keeps and `value` is the new one.

- `property name as String = "";` can be read and written.
- `private set` (or `protected set`): read only from outside.
- `property id as Int init;` is set in the constructor only.
- `get` alone or `set` alone is allowed, as are `open property` and `override property`.

`protected` is like `private`, but child classes see it.

```nawa
import Nawa.IO;

class Account
    public
        property owner as String private set;
        property balance as Int = 0
            get
                return field;
            end
            set
                requires value >= 0
                field = value;
            end
        end

        function Account(owner as String) as Self
            self.owner = owner;
        end
    end
end

function main() as Void
    var account = new Account("Sara");
    account.balance = 10;
    account.balance += 5;
    echo! "${account.owner} ${account.balance}";
end
```

```text
Sara 15
```

### Several constructors

A class may have more than one constructor. `as Self` may be left out. The first kind sets the
fields itself; each extra one starts with `self(...)`, which makes the object with another
constructor, and then goes on. So no constructor can leave a field without a value.

- The constructor that fits the values is taken. Among several, the one needing the fewest
  defaults, then the one whose parameter types are the values' own. A tie is an error.
- `super(...)` picks among the parent's constructors by the same rules; a private one cannot be
  called. A child does not inherit them: one without a constructor of its own runs the first kind.
- `self(...)` and `super(...)` run on the one object being made; no second object is created. The
  fields' starting values are set once, by the first kind, and `invariant` is checked once, after
  `new` has finished.
- Before `self(...)` there is no object: `requires` and `old(...)` of such a constructor cannot read
  `self`. In an `open` class it uses `self` for fields only, like every constructor there.
- Constructors that call each other in a circle are refused.
- A generic class may have several too, and `new Box(5)` may leave out the type when the values
  say it.
- The extra ones take their values plainly (no `ref`, `take`, `mut` or `borrow`).

Accessors may also follow `with`: `with private set`, `with public get and private set`, or
`with public get, private set` (either order). Either accessor can be narrower than the property,
never wider: `with protected get` lets only the class and its children read it. An accessor that is
not written keeps the property's own visibility.

Constraints may be joined with `and`, and classes and records check them too. `Iterable` (arrays,
lists, strings) and `Stringifiable` (anything that has a value) are also constraints.

An example is in [Generics and constructors](GENERICS-AND-CONSTRUCTORS.md).

### Primary constructors, static classes and anonymous classes

```nawa
import Nawa.IO;

interface Speaker
    function speak() as String;
end

class Rect(width as Int, height as Int = 1)
    public
        property area as Int
            get
                return self.width * self.height;
            end
        end
    end
end

static class Maths
    public
        static function twice(n as Int) as Int
            return n * 2;
        end
    end
end

function main() as Void
    echo! new Rect(3, 4).area;
    echo! Maths.twice(21);
    var who = "Nawa";
    var speaker = new class(name as String = who) implements Speaker
        public
            function speak() as String
                return "hello from ${self.name}";
            end
        end
    end;
    echo! speaker.speak();
end
```

```text
12
42
hello from Nawa
```

An anonymous class does not see the function's variables; pass what it needs between the parentheses.

### Patterns in match

Besides values and ranges, a `case` can ask a question: a comparison (`< 0`, `!= 3`), `and`, `or`,
`not`, the shape of an object (`{x: 0, y: > 5}`), or the shape of a list (`[1, _, ..]`, where `_` is
any one element and `..` any number of them).

```nawa
import Nawa.IO;

function describe(numbers as Array of Int) as String
    return match numbers
        case [] => "empty";
        case [_] => "one";
        case [1, .., > 3] => "from 1 to big";
        else => "other";
    end;
end

function main() as Void
    echo! describe([]);
    echo! describe([1, 5, 9]);
    var age = 30;
    match age
        case < 0, > 130 then echo! "?";
        case >= 18 and < 60 then echo! "adult";
        else echo! "other";
    end
end
```

```text
empty
from 1 to big
adult
```

## 10. record

A data type whose fields are set once, compared and printed by value.

```nawa
import Nawa.IO;

record Point(x as Int, y as Int);

function main(args as Array of String) as Void
    var a = new Point(1, 2);
    var b = new Point(1, 2);
    echo! a;
    echo! a == b;
    echo! a.x + b.y;
end
```

```text
Point(x: 1, y: 2)
true
3
```

### struct

A `struct` is like a `record` (value comparison and printing, `invariant`, methods), and the
variable holding it can change a field. The change affects that variable only; other copies keep
their value.

```nawa
import Nawa.IO;

struct Point(x as Int, y as Int);

function lifted(point as Point) as Point
    point.y = 100;
    return point;
end

function main() as Void
    var a = new Point(1, 2);
    var b = a;
    b.x = 9;
    echo! a;
    echo! b;
    echo! lifted(a);
    echo! a;
end
```

```text
Point(x: 1, y: 2)
Point(x: 9, y: 2)
Point(x: 1, y: 100)
Point(x: 1, y: 2)
```

- A change is written through a plain variable name: `a.x = 1`. For a struct inside another struct
  or in an array: take a copy, change it and put it back.
- Methods of a struct do not change it: `var next = self; next.x = 1; return next;`.
- Today every change makes a copy on the heap. Storing structs in place is a speed improvement not
  done yet, and will not change what programs do.

## 11. Collections

| Type | Holds |
|---|---|
| `Array of T` | elements of one type |
| `List` | mixed types, including lists inside lists |
| `Tuple of (A, B)` | a fixed number of values that do not change |
| `Map of (K, V)` | keys and values |

```nawa
import Nawa.IO;

function main(args as Array of String) as Void
    var numbers = [3, 1, 2];
    numbers.add(5);
    numbers.sort();
    var last = numbers.removeAt(3);
    echo! "${numbers.length} ${numbers[0]} ${last}";

    var mixed as List = [1, "two", [3, true]];
    echo! mixed.length;

    var (name, age) = ("Ahmed", 40);
    echo! "${name} ${age}";

    var stock as Map of (String, Int) = ["router": 3];
    stock["switch"] = 7;
    echo! stock["router"] ?? 0;
    echo! stock["cable"] ?? 0;
    echo! stock.has("switch");
    for key in stock.keys() do
        echo! key;
    end
end
```

```text
3 1 5
3
Ahmed 40
3
0
true
router
switch
```

An empty `Map` is written `[:]`. `m[key]` is `null` when the key is missing.

`echo!` and `${...}` print whole collections, and `${...}` may contain strings:

```nawa
import Nawa.IO;

function main(args as Array of String) as Void
    var names = ["a", "b"];
    echo! names;
    echo! ["router": 3];
    echo! "${(1, "two")} ${names.join("-")}";
end
```

```text
[a, b]
[router: 3]
(1, two) a-b
```

### Reading where there may be nothing

`a[i]` stops the program when `i` is outside the array. These ask first:

```nawa
import Nawa.IO;

function main(args as Array of String) as Void
    var ports = [22, 80];
    echo! ports.getOr(5, 443);
    echo! ports.getOrNull(1) ?? 0;

    var (found, port) = ports.tryGet(0);
    if found then
        echo! port ?? 0;
    end

    echo! ports.removeAtOrNull(9) ?? -1;

    var stock as Map of (String, Int) = ["router": 3];
    echo! stock["cable"] ?? 0;
    echo! stock.has("cable");
end
```

```text
443
80
22
-1
0
false
```

`tryGet` is for arrays whose items may be `null`: it says whether there is an item at all. A `Map` has
`tryGet(key)` for the same reason: `map[key]` gives `null` both for a missing key and for a stored `null`.
Otherwise `map[key] ?? other` is enough. Because `tryGet` is now a method of the library's `Map`, a program that
added its own `tryGet` to `Map` with `extend` has to give it another name. These are in the front end written in Nawa.

## 12. Any and is

`Any` accepts every value; `is` tests the type and narrows it.

```nawa
import Nawa.IO;

function describe(value as Any) as String
    if value is Int then
        return "number ${value + 1}";
    end
    if value is String then
        return "text of ${value.length}";
    end
    return "other";
end

function main(args as Array of String) as Void
    echo! describe(4);
    echo! describe("four");
    echo! describe(true);
end
```

```text
number 5
text of 4
other
```

## 13. Generics

```nawa
import Nawa.IO;

class Stack of T
    private
        var items as Array of T = [];
    end
    public
        function push(item as T) as Void
            self.items.add(item);
        end
        function pop() as T
            requires self.items.length > 0

            return self.items.removeAt(self.items.length - 1);
        end
    end
end

function first of T(items as Array of T) as T
    return items[0];
end

function main(args as Array of String) as Void
    var stack = new Stack of String();
    stack.push("a");
    stack.push("b");
    echo! stack.pop();
    echo! first([7, 8]);
end
```

```text
b
7
```

### Generic methods

A method can have type names of its own, besides the class's; they are found from the arguments.
Each new set of types gets its own copy, so such a method cannot be `open`, `override` or part of an
`interface`.

### Generic functions that create generic classes

A function that writes `Box of T` inside must be called with the type: `boxed of Int(5)`. The
compiler checks it with each type it is called with, so a function nobody calls is not checked.

```nawa
import Nawa.IO;

class Box of T
    public
        var item as T? = null;

        function put(value as T) as Void
            self.item = value;
        end

        function changed of U(change as function(T) as U, fallback as U) as U
            var item = self.item;
            if item == null then
                return fallback;
            end
            return change(item);
        end
    end
end

function boxed of T(value as T) as Box of T
    var box = new Box of T();
    box.put(value);
    return box;
end

function main() as Void
    var number = boxed of Int(5);
    echo! number.changed(function(x as Int) => "number ${x}", "nothing");
end
```

```text
number 5
```

### Generic methods

A method may have its own type parameters. Write them with `of`, or let the values say them.
A generic method cannot be used as a value: write a function value.

An example is in [Generics and constructors](GENERICS-AND-CONSTRUCTORS.md).

### Constraints on T

`of T as Comparable` (numbers, strings and characters, compared with `<`), `of T as Number`
(arithmetic), and `of T as Name` for a class or interface.

```nawa
import Nawa.IO;

function biggest of T as Comparable(a as T, b as T) as T
    if a > b then
        return a;
    end
    return b;
end

echo! biggest(3, 9);
echo! biggest("pear", "apple");
```

```text
9
pear
```

## 14. Functions as values

`function(x as Int) => x * 2` is a function without a name, of type `function(Int) as Int`. If it
only reads an outer variable it takes a **copy** when it is created. If it changes it, the variable
is shared between the two (`var` variables and parameters, not the `for` variable).

```nawa
import Nawa.IO;

function apply(items as Array of Int, change as function(Int) as Int) as Int
    var total = 0;
    for item in items do
        total += change(item);
    end
    return total;
end

function main(args as Array of String) as Void
    var factor = 10;
    var times = function(x as Int) => x * factor;
    echo! apply([1, 2, 3], times);
end
```

```text
60
```

### A function inside a function

```nawa
import Nawa.IO;

function sum(numbers as Array of Int) as Int
    var total = 0;
    function take(i as Int)
        if i < numbers.length then
            total += numbers[i];
            take(i + 1);
        end
    end
    take(0);
    return total;
end

echo! sum([1, 2, 3]);
```

```text
6
```

A local function sees the outer variables and can call itself, but has no `of`, `throws`,
`requires` or default values.

### Passing values along: `|>` and compose

`x |> f(y)` is `f(x, y)`. `compose(f, g)` is a function that does `f` and then `g`. A function
declared without `as` returns nothing.

```nawa
import Nawa.IO;

function twice(x as Int) as Int
    return x * 2;
end

function add(a as Int, b as Int) as Int
    return a + b;
end

function show(x as Int)
    echo! x;
end

5 |> twice |> add(1) |> show;
var both = compose(twice, function(x) => "<${x}>");
echo! both(4);
```

```text
11
<8>
```

### Event

```nawa
import Nawa.IO;
import Nawa.Event;

var saved = new Event of String();
var number = saved.add(function(name as String)
    echo! "saved ${name}";
end);
saved.emit("a.txt");
saved.remove(number);
saved.emit("b.txt");
```

```text
saved a.txt
```

### Parameters without types

A function outside a class may leave a parameter's type out. The compiler takes it from each call,
makes a copy for each set of types and checks it, so a mistake appears at compile time. The return
type comes from the first `return`.

```nawa
import Nawa.IO;

function add(a, b)
    return a + b;
end

echo! add(1, 2);
echo! add("a", "b");
```

```text
3
ab
```

- A function that calls itself must write its return type.
- It cannot be passed as a value (`var f = add;`) because it has no single type.
- A function nobody calls is not checked.
- A nameless `function(a, b)` takes its types from the place that receives it.

### Callbacks with generic functions

A generic function takes function values whose types use its `of` names. A nameless `function(a, b)`
is read after the other arguments, so it may be written before the argument that says what `T` is.

```nawa
import Nawa.IO;

function best of T(items as Array of T, better as function(T, T) as Bool) as T
    var found = items[0];
    for item in items do
        if better(item, found) then
            found = item;
        end
    end
    return found;
end

echo! best([3, 9, 2], function(a, b) => a > b);
```

```text
9
```

A generic function that builds a generic class or calls another generic function with its own `T`
is copied for each type, and its types are written: `mergeSort of Int(items, less)`. What function
values cannot do yet is listed in [Callbacks](CALLBACKS.md).

## 15. Errors

`throw` raises an `Error` or a class that inherits from it. A function that can let an error out must
declare `throws`.

- `throws Empty` or `throws Empty, Other` names the kinds; each includes its subclasses.
- `throws` alone means any `Error`.
- The compiler checks that every declared error is caught or declared again.
- The names must be on the **same line** as `throws`.

```nawa
import Nawa.IO;

class Empty inherits Error
    public
        function Empty() as Self
            super("nothing to share");
        end
    end
end

function share(total as Int, people as Int) as Int throws Empty, Error
    if total == 0 then
        throw new Empty();
    end
    if people == 0 then
        throw new Error("no people");
    end
    return total / people;
end

function main(args as Array of String) as Void
    for people in [2, 0] do
        try
            echo! share(10, people);
        catch e as Empty
            echo! "empty: ${e.message}";
        catch e as Error
            echo! "error: ${e.message}";
        end
    end
end
```

```text
5
error: no people
```

Runtime errors such as division by zero or a bad index are not `Error`s; they stop the program.

### defer

`defer` delays a statement until its block ends, by any way: the end, `return`, `break`, `continue`
or an error leaving it. The last one written runs first.

```nawa
import Nawa.IO;

function work() as Void throws
    defer echo! "closed";
    echo! "opened";
    defer echo! "saved";
    throw new Error("disk is full");
end

function main() as Void
    try
        work();
    catch e as Error
        echo! e.message;
    end
end
```

```text
opened
saved
closed
disk is full
```

- The statement is a call or an assignment, evaluated when it runs, not when it is written.
- The value of `return` is computed before the deferred statements.
- No error may leave a deferred statement, and runtime errors do not run it.

### Result

`throws` suits an error that must travel up. To keep the outcome as a value (store it, send it,
decide later) use `Result of T`, a built-in `enum` needing no `import`: `Ok(value)` or `Err(error)`.
`try` before a call that throws turns it into a `Result`.

```nawa
import Nawa.IO;

function half(n as Int) as Int throws
    if n % 2 != 0 then
        throw new Error("${n} is odd");
    end
    return n / 2;
end

function main() as Void
    for n in [8, 7] do
        var result_ as Result of Int = try half(n);
        match result_
            case Ok(value) then
                echo! value;
            case Err(error) then
                echo! error.message;
        end
        echo! result_.getOr(0);
    end
end
```

```text
4
4
7 is odd
0
```

- `isOk()`, `getOr(other)`, and `get()` returns the value or throws the error again.
- `try` needs a written type (`Result of Int`) on the variable, parameter or `return`.
- A type of your own called `Result` takes precedence.

`map`, `andThen`, `mapError` and `orElse` chain steps that can fail (the value keeps type `T`).

## 16. extend

Adds functions to `String`, `List` and `Array of T`. A function that changes the array is written
`mutating`.

```nawa
import Nawa.IO;

extend String
    function shout() as String
        return self.toUpper() + "!";
    end
end

extend Array of Int
    function total() as Int
        var sum = 0;
        for n in self do
            sum += n;
        end
        return sum;
    end
end

function main(args as Array of String) as Void
    echo! "nawa".shout();
    echo! [1, 2, 3].total();
end
```

```text
NAWA!
6
```

### Another name for a type

```nawa
import Nawa.IO;

type Price = Int;
type Stock = Map of (String, Price);

function main() as Void
    var stock as Stock = ["pen": 3, "book": 20];
    for name, price in stock do
        echo! "${name} ${price}";
    end
end
```

```text
pen 3
book 20
```

### Array functions

```nawa
import Nawa.IO;

function main() as Void
    var numbers = [3, 1, 2];
    echo! numbers.map(function(n as Int) => n * 10);
    echo! numbers.filter(function(n as Int) => n > 1);
    echo! numbers.reduce(0, function(total as Int, n as Int) => total + n);
    numbers.sortBy(function(a as Int, b as Int) => a < b);
    echo! numbers.join(" < ");
end
```

```text
[30, 10, 20]
[3, 2]
6
1 < 2 < 3
```

Also: `find`, `any`, `all`, `count`, `indexOf`, `copy`, `insert`, `reverse`. `var b = a;` refers to
the same array; use `a.copy()` for another one (shallow: elements that are objects stay shared).
This applies to an array inside a `record` or `struct` too.

## 17. Macros

A macro is expanded where it is used, at compile time, and its own variables do not clash with yours.

```nawa
import Nawa.IO;

macro swap!(a as Expr, b as Expr)
    var temp = a;
    a = b;
    b = temp;
end

function main(args as Array of String) as Void
    var temp = 1;
    var other = 2;
    swap! temp, other;
    echo! "${temp} ${other}";
end
```

```text
2 1
```

## 18. Standard library

| Import | Contents |
|---|---|
| `Nawa.IO` | `echo!` |
| `Nawa.Math` | `abs` `min` `max` `sqrt` `approxEqual` |
| `Nawa.File` | `File.read` `write` `append` `lines` `readBytes` `writeBytes` `exists` `delete` |
| `Nawa.Process` | `Process.run` |
| `Nawa.Text` | `StringBuilder` |
| no import | `Console.writeLine` `Console.readLine` `Memory.collect`, string and collection functions |

The full list is in [Standard library](STDLIB.md).

```nawa
import Nawa.IO;
import Nawa.Math;

function main(args as Array of String) as Void
    echo! Math.max(3, 9);
    echo! Math.approxEqual(0.1 + 0.2, 0.3);
    for word in " a b ".trim().split(" ") do
        echo! word;
    end
end
```

```text
9
true
a
b
```

`File.read(path)` returns `null` when reading fails and `File.write(path, text)` returns `false`.
`args` holds what you type after the file name.

Binary files: `File.readBytes(path)` returns `Array? of Int` (each byte 0 to 255); `writeBytes`
returns `false` and writes nothing when a value is out of range.

`Process.run(program, args)` runs another program and waits; the arguments reach it unchanged,
without a shell. It returns `null` when the program could not be started, otherwise `code`, `output`
and `errors`:

```nawa
import Nawa.IO;
import Nawa.Process;

function main() as Void
    var made = Process.run("no-such-program", ["--version"]);
    if made == null then
        echo! "not found";
    else
        echo! "${made.code}: ${made.output}";
    end
end
```

```text
not found
```

Memory is collected automatically. `Memory.collect()` asks for a collection now.

- `Memory.used()`: bytes the program holds.
- `Memory.limit(bytes)`: holding more, even after collecting, stops with `memory limit exceeded`.
  `0` removes the limit.
- The default limit is 4 GiB; the environment variable `NAWA_MAX_MEMORY` (bytes) changes it.
- Reading a file larger than what is left returns `null`; extra output of `Process.run` is dropped.
- `Process.run(program, args, 2000)`: a program passing the time (milliseconds) is stopped and `code`
  is `-1`.
- Code can be nested about 6000 levels deep.

### The Nawa library

| `import` | Contents |
|---|---|
| `Nawa.Path` | `join` `name` `stem` `extension` `parent` |
| `Nawa.Directory` | `list` `create` `delete` (empty only) `exists` |
| `Nawa.Env` | `get` (environment variables) and `exit(code)` |
| `Nawa.Time` | `now()` in milliseconds and `sleep` |
| `Nawa.Random` | `new Random(seed)`, `between(low, high)`, `array.shuffle(random)` |

`Console.error(text)` writes to standard error without an `import`. `Random` is not suitable for
passwords. `Env.exit` ends the program at once, without running `defer`.

```nawa
import Nawa.IO;
import Nawa.Path;
import Nawa.Random;

function main() as Void
    var file = Path.join("data", "names.txt");
    echo! "${Path.stem(file)} ${Path.extension(file)}";

    var random = new Random(42);
    var cards = [1, 2, 3, 4, 5];
    cards.shuffle(random);
    echo! cards;
end
```

```text
names txt
[5, 4, 2, 1, 3]
```

### Nawa.Json

`Json.parse(text)` reads a string into a `Json` value; `write()` gives one line and `pretty()`
several. Bad input throws `JsonError` with the line and column.

For a class or record that `implements Serializable` the compiler writes `toJson()` and
`fromJson(json)` from its public fields and properties. Allowed types: `Int`, `Float`, `Bool`,
`String`, `enum`, `Json` and other `Serializable` classes, with `?`, `Array of` and
`Map of (String, ...)`. It must have no parent, no children and no `of`.

```nawa
import Nawa.IO;
import Nawa.Json;

record Port(number as Int, name as String = "?") implements Serializable;

try
    var port = Port.fromJson(Json.parse("{\"number\": 8}"));
    echo! port;
    echo! port.toJson().write();
    echo! Json.parse("[1, [2, 3]]").at(1).at(0).asInt();
    Json.parse("[1,]");
catch e as JsonError
    echo! e.message;
end
```

```text
Port(number: 8, name: ?)
{"number":8,"name":"?"}
2
bad JSON at line 1, column 4: expected a value
```

## 19. Programs in several files

`import shop.Order;` loads `shop/Order.nw`, relative to the folder of the main file. An imported
file holds declarations only, no statements outside functions.

### A private name for a file: as

`import shop.Order as o;` reaches everything in the file through `o`: `o.total(order)` and
`var order as o.Order = new o.Order();`.

- When every importer uses `as`, its names are separate, so you can have your own `total` next to
  `o.total`. If any file imports it without `as`, the names are shared, and `o.total` still works.
- In the separate case the full name appears when printing: `shop.Order.Item(...)`.
- `extend` and `macro` stay global, and `Nawa.*` has no `as`.

## 20. Tests

A `test` block runs with `nawa test x.nw`; each starts with fresh memory.

```nawa
import Nawa.IO;

function double(n as Int) as Int
    return n * 2;
end

test "double"
    assert double(4) == 8;
    assert double(0) == 0;
end

function main(args as Array of String) as Void
    echo! double(21);
end
```

```text
42
```

## 21. Commands

| Command | What it does |
|---|---|
| `nawa file.nw [args]` | run the program |
| `nawa test file.nw` | run its tests |
| `nawa tokens file.nw` | print the tokens, one per line (`nawa selfhost/lex.nw file.nw` is the same with the lexer written in NAWA) |
| `nawa expressions file` | each line is an expression: print its tree (`selfhost/parse.nw file`) |
| `nawa statements file` | pieces of code separated by `---`: print each tree (`selfhost/parse.nw statements file`) |
| `nawa tree file.nw` | print the tree of the declarations (`selfhost/parse.nw tree file.nw`) |
| `nawa linked file.nw` | print the whole program, imports and library included, after macros (`selfhost/link.nw lib/Nawa file.nw`) |
| `nawa declarations file.nw` | first stage of type checking: declaration names and the order of each class (`selfhost/check.nw lib/Nawa file.nw declarations`) |
| `nawa checked file.nw` | the whole type check at once: `ok` or the first error, and the generic copies asked for (`selfhost/check.nw lib/Nawa file.nw`) |
| `nawa prepared file.nw` | the program after checking, generic copies and the rewriting of `spawn` and channel loops (`selfhost/ready.nw lib/Nawa file.nw`) |
| `nawa selfhost/ir.nw lib/Nawa file.nw` | the lowering of the compiler written in NAWA, with the same output as `nawa ir`; what it does not cover says `not yet: ...` |
| `nawa selfhost/build.nw lib/Nawa file.nw out.ll`, then `nawa link out.ll -o out` | a native program from the compiler written in NAWA; it can build itself |
| `nawac [--fast] file.nw [-o name]` | that compiler in one step, running clang itself. Build it once with `nawa build selfhost/nawac.nw -o nawac`; `--fast` compiles faster without optimising |
| `nawa setup [folder]` | write the library and runtime `nawac` needs (default `~/.nawa`; set `NAWA_HOME` for another). Run again after updating `nawa` |
| `nawa build file.nw [-o name]` | make a native executable (needs `clang`) |
| `nawa` or `nawa repl` | start the REPL (`:help`, `:reset`, `:quit`) |

Without installing: `cargo run -- file.nw` (the legacy front end written in Rust). Every command, option and
environment variable is in the [command line reference](CLI.md).

## 22. Strings

`s[i]` is a character (`Char`) and `s[a..b]` a new string (`..<` leaves the end out); slicing works
on arrays too. Strings cannot be changed, and positions count characters, not bytes.

```nawa
import Nawa.IO;

function main(args as Array of String) as Void
    var name = "Nawa لغة";
    echo! name[0];
    echo! name[0..<4];
    echo! ["a", "b", "c", "d"][1..2].join(",");
    for c in "ab" do
        echo! c.code();
    end
    echo! name.indexOf("لغة") ?? -1;
    echo! name.replace("Nawa", "نوا");
    echo! "7".padLeft(3, '0');
    echo! "-".repeat(5);
    echo! 3.14159.toFixed(2);
    echo! ["a", "b"].join(", ");
    echo! '5'.isDigit();
    echo! Char.from(65) ?? '?';
end
```

```text
N
Nawa
b,c
97
98
5
نوا لغة
007
-----
3.14
a, b
true
A
```

Also: `startsWith`, `endsWith`, `padRight`, `isLetter`, `isAlphanumeric`, `isWhitespace`.

### Multi-line strings

The indentation of the closing `"""` is removed from every line. Escapes, `\u{...}` included, and `${...}` work
as in an ordinary string.

```nawa
import Nawa.IO;

function main(args as Array of String) as Void
    var text = """
        first line
          second line
        """;
    echo! text;
end
```

```text
first line
  second line
```

### StringBuilder

Much faster than `+=` when building a large string piece by piece.

```nawa
import Nawa.IO;
import Nawa.Text;

function main(args as Array of String) as Void
    var builder = new StringBuilder();
    for i in 1..3 do
        builder.add(i);
        builder.add(";");
    end
    echo! builder.toString();
    echo! builder.length;
end
```

```text
1;2;3;
6
```

### Deeply nested arrays

`Array with depth 3 of Int` is `Array of Array of Array of Int` written shorter. The depth is a
number from 1 to 64, and inner arrays are not created automatically. (New front end only.)

### Rectangular arrays

    var matrix as Array of Int[10, 20];        // 200 zeros
    matrix[2, 5] = 100;
    var names as Array of String[2, 2] = "x";  // the starting value of every element

    function trace(m as Array with rank 2 of Int) as Int
        var sum = 0;
        for i in 0..<m.shape()[0] do
            sum += m[i, i];
        end
        return sum;
    end

Sizes are fixed after creation and every index is checked. `var b = matrix;` is not a copy;
`matrix.copy()` is. Details: [Arrays](ARRAYS.md). (New front end only.)

### Writing shortcuts

- `a[^1]` is the last element; `a[0..^1]` is everything but the last.
- `[..a, 5, ..b]` puts the elements of lists into a new list.
- `user?.name = "x";` runs only when `user` is not `null`.
- `r"C:\new"` is a raw string; `\u{48}` is a character by its number.
- `nameof(user.name)` gives `"name"`.
- `var p as Point = new(1, 2);`
- A last `params` parameter (outside classes) takes any number of values; with a ready list: `f(..a)`.
- A function value may omit parameter types when the receiving place knows them.
- Statements outside any function form `main`; then do not write `main` yourself.

```nawa
import Nawa.IO;

function total(params numbers as Array of Int) as Int
    return numbers.reduce(0, function(a, b) => a + b);
end

var items = [1, 2, 3];
echo! items[^1];
echo! [0, ..items];
echo! total(4, 5);
echo! total(..items);
echo! items.map(function(x) => x * 10);
echo! r"C:\new";
```

```text
3
[0, 1, 2, 3]
9
6
[10, 20, 30]
C:\new
```

## 23. Numbers and Decimal

```nawa
import Nawa.IO;

function main(args as Array of String) as Void
    echo! 1_000_000;
    echo! 0xFF;
    echo! 0b1010;
    echo! 2 ** 10;
    echo! (6 & 3) | (1 << 4);
    echo! 5 ^ 1;
    echo! ~0;
end
```

```text
1000000
255
10
1024
18
4
-1
```

### Decimal for money

`Float` is approximate and unsuitable for money. `Decimal` is an exact built-in type (no `import`),
written with a trailing `d`.

```nawa
import Nawa.IO;

function main(args as Array of String) as Void
    echo! 0.1 + 0.2;
    echo! 0.1d + 0.2d;
    var price = 19.99d;
    echo! price * 3d;
    echo! 10.00d / 4d;
    echo! 1d / 3d;
    echo! 2.675d.round(2);
    echo! 5d.toFixed(2);
    var typed = Decimal("12.50") ?? 0d;
    echo! typed + Decimal(1);
end
```

```text
0.30000000000000004
0.3
59.97
2.50
0.3333333333333333
2.68
5.00
13.50
```

- `Int` mixes with it in arithmetic and comparison, because nothing is lost.
- `Float` does not: `price * 0.5` is an error; write `price * 0.5d`.
- `+ - *` are exact. Division keeps up to 16 places, rounding halves to even.
- `round` and `toFixed` round halves away from zero, to 0 to 28 places.
- About 38 digits; beyond that you get `Decimal overflow`, not a wrong result.
- `Decimal(1.5)` is an error on purpose: the `Float` is already inexact.

## 24. Other types

### Without import

`Integer`, `Double`, `Boolean` and `Character` are other names for `Int`, `Float`, `Bool` and
`Char`. `Byte` is 0 to 255: the check happens when a value is stored in it, and arithmetic on it
gives an `Int`.

```nawa
import Nawa.IO;

function main(args as Array of String) as Void
    var b as Byte = 200;
    echo! b + b;
    var n as Integer = 100;
    b += n;
end
```

```error
300 does not fit in Byte
```

### Set

Each value once, in insertion order.

```nawa
import Nawa.IO;

function main(args as Array of String) as Void
    var a = new Set of String();
    a.add("router");
    a.add("switch");
    echo! a.add("router");
    echo! a.length;
    var b = new Set of String();
    b.add("switch");
    echo! a.except(b).items().join(", ");
    echo! a.contains("switch");
end
```

```text
false
2
router
true
```

Functions: `add` `remove` `contains` `clear` `items` `union` `intersect` `except` and `length`.
Allowed values: `Int`, `String`, `Char`, `Bool`, `enum` and the sized types.

### From Nawa.Types

```nawa
import Nawa.IO;
import Nawa.Types.*;

function main(args as Array of String) as Void
    var port as Word = 8080;
    var small as ShortString = "abc";
    var big = UnsignedInteger64("18446744073709551615") ?? UnsignedInteger64(0);
    echo! port;
    echo! small;
    echo! big;
    echo! Word("70000") == null;
end
```

```text
8080
abc
18446744073709551615
true
```

| Type | Range or meaning |
|---|---|
| `Bit` | 0 or 1 |
| `Short` | -32768 to 32767 |
| `Word` | 0 to 65535 |
| `Int32` `SignedInteger32` | signed 32 bits |
| `UnsignedInteger32` | 0 to 4294967295 |
| `Long` `Int64` `SignedInteger` `SignedInteger64` | same as `Int` |
| `UnsignedInteger` `UnsignedInteger64` | 0 to 18446744073709551615 |
| `Float32` | 32-bit precision |
| `Float64` `Real` | same as `Float` |
| `AnsiCharacter` | character code 0 to 255 |
| `WideCharacter` | character code 0 to 65535 |
| `ShortString` | up to 255 characters |
| `AnsiString` | characters 0 to 255 |
| `WideString` | same as `String` |

- A value out of range is an error; it does not wrap.
- `Short("12")` is `null` when the string is not a number in range.
- `is` does not work with sized types (use `is Int`), except `UnsignedInteger64`.
- A type or function of your own with one of these names takes precedence.

## 25. Tasks and channels

`spawn` runs a function as a separate task (a green thread), and `wait` waits for its result:

```nawa
import Nawa.IO;

function square(x as Int) as Int
    return x * x;
end

var a = spawn square(3);
var b = spawn square(4);
echo!(a.wait() + b.wait());
```

```text
25
```

Tasks talk through a `Channel`:

```nawa
import Nawa.IO;

function produce(out as Channel of Int)
    for i in [1..3] do
        out.send(i);
    end
    out.close();
end

var numbers = new Channel of Int();
spawn produce(numbers);
for n in numbers do
    echo!("got ${n}");
end
```

```text
got 1
got 2
got 3
```

| Operation | Meaning |
|---|---|
| `spawn f(x)` | start `f(x)` as a task; gives a `Task of T` |
| `task.wait()` | wait for the task and take its value |
| `task.done()` | has it finished |
| `new Channel of T()` | unbuffered: `send` waits for a receiver |
| `new Channel of T(n)` | `n` places: `send` waits only when full |
| `send` / `receive` | `receive` returns `null` when the channel is closed and empty |
| `close` | no more values will come |
| `for x in channel` | receive until closed and empty |
| `Scheduler.pause()` | give the turn to other tasks |

Rules:

- One task runs at a time. The turn moves when a task waits (`wait`, `send`, `receive`), sleeps
  (`Time.sleep`) or ends, so the order is the same every run and there are no locks.
- This organizes work; it does not use more than one core. A long loop or `Console.readLine` stops
  the other tasks until it ends.
- The program ends only when all tasks end. A task receiving from a channel needs it closed.
- When all tasks wait for each other, the program stops with `deadlock` and the line.
- A task cannot `throw` to its waiter. Catch inside and return a value or a `Result`.
- The arguments of `spawn f(x)` are evaluated inside the task when it starts.

## 26. Current limits

- Arrays are passed by reference, so whoever holds the reference can change them.
- No function overloading: two functions with one name are an error.
- No external libraries and no package manager.

## 27. Systems features

Pointers, `Slice`, `unsafe`, manual memory and C calls are for built programs only (`nawa build`).
See [NAWA Systems](SYSTEMS.md) and `examples/systems/reading.nw`. Owned buffers and borrowing work
on both: [Ownership](OWNERSHIP.md).
