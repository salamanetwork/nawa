# Nawa

لغة برمجة كائنية ثابتة الأنواع، هويتها **البرمجة بالعقود**.

Nawa is a small statically typed, object-oriented language built around
**Programming by Contract**. It has an interpreter with its own bytecode VM and
garbage collector, written in Rust with no external crates.

> Version 0.5: a learning project, not ready for production.

The [language guide](docs/GUIDE.md) (in Arabic) explains every feature with examples.
The [book](docs/ar/README.md) (in Arabic) tells the history, how the compiler works and what comes next.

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

The front end of the language is the one written in Nawa (`selfhost/`). `nawa` uses it for
running, testing, the REPL and building, from `nawa-front` next to it (or `NAWA_FRONT`).
When it is missing, `nawa` says so and stops. Make it once after building:

```
cargo build --release
target/release/nawa --legacy-front build selfhost/module.nw -o target/release/nawa-front
export NAWA_LIBRARY=$PWD/lib/Nawa
target/release/nawa --version        # says which front end is used
```

The legacy front end in Rust is Stage 0, and is used only when asked for: `--legacy-front`,
or `NAWA_LEGACY_FRONT=1` (which `.cargo/config.toml` sets for `cargo run` and `cargo test`).
New language features are added to the Nawa front end only. `tools/dist.py` makes a folder
with all that is needed.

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
  than the VM (needs clang from LLVM 23.1; `NAWA_CLANG` names another one). It builds the
  whole language, and behaves as the VM does (see `docs/M5.md`).
  Errors show the source line; `--no-source` leaves the source out
- `defer file.close();` runs when the block is left, also by an error; `Memory.collect()`
  asks the collector to run now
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
- Owned memory outside the collector: `owned Buffer of Int32(n)`, `move` and `take`, freed on
  every way out; `borrow` and `borrow mut` lend it as a `View` or `MutableView`, checked at
  compile time (`docs/ar/OWNERSHIP.md`, in Arabic)

## Design rules

- Methods and classes are closed unless marked `open`.
- A field can only be changed through `self`.
- In the constructor of an `open` class, `self` is only used for fields.
- Invariants are checked for calls from outside the object.

## Known limitations

- Arrays are passed by reference, so a copy of the reference can change
  another object's array.
- No function overloading.
- A `null` check narrows local variables and parameters only, not fields.
- No external libraries or package manager.

## Layout

In `selfhost/`: `Loader` → `Lexer` → `Parser` → `Expand` (macros) → `Generics` → `Checker` →
`Lower` (NIR), then either `ModuleWriter` for the VM in `src/` (`module` → `vm`) or `Llvm` for
clang and the runtime in `runtime/`. `src/` also holds the legacy front end.

The standard library is in `lib/`, written in Nawa. Its `native` functions are
implemented in `src/builtins.rs`.
