# Nawa

لغة برمجة كائنية ثابتة الأنواع، هويتها **البرمجة بالعقود**.

Nawa is a small statically typed, object-oriented language built around
**Programming by Contract**. It has an interpreter with its own bytecode VM and
garbage collector, written in Rust with no external crates.

> Version 0.4: a learning project, not ready for production.

The [language guide](docs/GUIDE.md) (in Arabic) explains every feature with examples.

## Example

```
import Nawa.IO;

class Account
    invariant self.balance >= 0.0

    private
        var balance as Float = 0.0;
    end

    public
        function deposit(value as Float) as Void
            requires value > 0.0
            ensures self.balance == old(self.balance) + value

            self.balance += value;
        end

        function total() as Float
            return self.balance;
        end
    end
end

function main(args as Array of String) as Void
    var account = new Account();
    account.deposit(50.0);
    echo! "Balance: ${account.total()}";
end
```

## Run

```
cargo test
cargo run -- examples/classes.nw
cargo run -- examples/inventory.nw
```

## Features

- Contracts: `requires`, `ensures`, `invariant`, `result`, `old()`; the invariants are
  also checked when an error leaves a public method
- Static type checking before execution
- Classes, single inheritance (`open` / `override`), interfaces, `static`, `const`
- `enum` (`Color.from(value)` gives `null` for an unknown value), arrays, default and named arguments
- `match` expressions with ranges, checked to cover every value
- Null safety: only `T?` accepts `null`, and it must be checked before use
- Hygienic AST macros (`echo!` is one)
- `??` gives a default for a `T?` value
- `echo!` and `${...}` also write collections (`[1, 2]`, `["a": 1]`, `(1, a)`), and `${...}`
  may hold strings: `"${names.join(", ")}"`
- `a?.b` reads a member or calls a method only when `a` is not `null`
- `+=`, `-=`, `*=`, `/=`, `%=`, `**=`, `&=`, `|=`, `^=`, `<<=` and `>>=`
- `Int(x)`, `Float(x)` and `String(x)`; text that is not a number gives `null`
- `for item in array`
- `nawa` with no file starts a REPL
- A runtime error shows the calls that led to it
- `test "name" ... end` with `assert`, run by `nawa test file.nw`
- `tests/all_features/` is one program that uses every feature; `cargo test` compares its
  output, so a new feature is added there too
- `nawa build file.nw [-o name]` makes a program of its own through LLVM, many times faster
  than the VM (needs clang from LLVM 23.1; `NAWA_CLANG` names another one). So far it builds
  numbers (also the sized types and `Decimal`), `Bool`, `Char`, `String` and its methods,
  arrays, maps, sets, tuples, `StringBuilder`, `Math`, records, classes, inheritance,
  interfaces, `invariant`, enums, `T?` and `null`, `echo!`, conditions, loops, `match`,
  functions and contracts; `List`, lambdas and `try`/`catch` come later (see `docs/M4.md`).
  Errors show the source line; `--no-source` leaves the source out
- Errors: `throw new Error("...")`, `try ... catch e as Error ... end`, and `throws StockError, OtherError` on functions
- `match` takes several values and a guard: `case 1, 2 when ready => ...;`
- Functions are values: `function(x as Int) => x * 2`, type `function(Int) as Int`
- Generics: `class Stack of T`, `new Stack of Int()`, `function first of T(...)`
- `Map of (K, V)`: `["a": 1]`; `m[key]` is `null` when missing
- `record Point(x as Int, y as Int);`: fields set once, `==` and printing by value
- `Tuple` groups values: `var (name, age) = ("Ahmed", 40);`
- `List` holds values of different types, nested as deep as needed
- `Any` holds any value; `value is Int` tests it and narrows the variable
- `extend String`, `extend List` and `extend Array of T` add methods; `mutating` ones may
  change the array
- Strings: `length`, `contains`, `split`, `trim`, `toUpper`, `toLower`, `indexOf`, `replace`,
  `startsWith`, `endsWith`, `repeat`, `padLeft`, `padRight`, `join`; `s[i]`, `for c in s`,
  `"""` multi-line strings; `import Nawa.Text;` for `StringBuilder`
- Slices of strings and arrays: `a[1..3]`, `a[0..<2]`
- Numbers: `1_000_000`, `0xFF`, `0b1010`, `**`, `& | ^ ~ << >>`
- A built-in `Decimal` for exact decimals: `19.99d * 3`
- `Integer`, `Double`, `Boolean`, `Character`, `Byte` and `Set of T`; `import Nawa.Types.*;`
  for `Short`, `Word`, `Int32`, `UnsignedInteger64`, `Float32`, `ShortString` and others
- Arrays: `add`, `contains`, `removeAt`, `sort`
- `Math`: `approxEqual`, `abs`, `min`, `max`, `sqrt`
- `Console.readLine()` gives a line, or `null` when the input ends
- Files: `File.read(path)` and `File.write(path, text)`
- Several files: `import shop.Order;` loads `shop/Order.nw`
- Mark-and-sweep garbage collector

## Design rules

- Methods and classes are closed unless marked `open`.
- A field can only be changed through `self`.
- In the constructor of an `open` class, `self` is only used for fields.
- Invariants are checked for calls from outside the object.

## Known limitations

- Arrays are passed by reference, so a copy of the reference can change
  another object's array.
- A generic function cannot create a generic class, and a class has no generic methods.
- A `null` check narrows local variables and parameters only, not fields.
- No external libraries or package manager.

## Layout

`loader` → `lexer` → `parser` → `expand` (macros) → `generics` → `checker` → `compiler` (layout) + `nir` (lower, verify, bytegen) → `vm` (+ `heap`, `builtins`)

The standard library is in `lib/`, written in Nawa. Its `native` functions are
implemented in `src/builtins.rs`.
