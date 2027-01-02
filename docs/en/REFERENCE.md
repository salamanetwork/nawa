# Language reference

[English](REFERENCE.md) | [العربية](../ar/REFERENCE.md)

The rules of the language as the NAWA front end implements them today. It is a description of the
implementation, not a formal specification. Examples are in the [guide](GUIDE.md); run-time
behaviour that both back ends must share is in [Semantics](SEMANTICS.md).

## 1. Source text

- Files are UTF-8 and end in `.nw`.
- Comments: `// to the end of the line` and `/* block */`; block comments do not nest.
- `/// line` and `/** block */` are [documentation comments](DOCUMENTATION-COMMENTS.md). They are comments:
  they change nothing in a program.
- A statement ends with `;` or with the end of its line ([optional semicolons](OPTIONAL-SEMICOLONS.md)).
- Long constructs go over several lines as the [style guide](NAWA-STYLE-GUIDE.md) shows; no continuation symbol exists.
- Blocks end with `end`.

### Identifiers

Letters (of any alphabet), digits and `_`, not starting with a digit. Case matters. A name ending in
`!` is a macro (`echo!`).

### Keywords

Reserved, they cannot be used as names:

```text
and as assert async await break case catch class const continue default define do else end
ensures enum false for function if implements import in inherits interface invariant is macro
match new not null of old open or override package private public record requires result return
self static struct super test then throw throws true try var when while
```

Contextual, keywords only in one position and ordinary names elsewhere:

```text
auto borrow defer each extend external immut init let move mut native owned params property
protected ref spawn take type unsafe
```

Some reserved words (`async`, `await`, `package`, `default`) are kept for future use.

### Literals

| Literal | Examples |
| --- | --- |
| `Int` | `42`, `1_000_000`, `0xFF`, `0b1010` |
| `Float` | `2.5` (digits on both sides of the point), `1e3`, `1.5e10`, `2.7E-15`, `1.3e+100` |
| `Decimal` | `19.99d`, `3d` |
| `Char` | `'a'`, `'\n'`, `'\u{48}'` |
| `String` | `"a ${x} b"`, `r"C:\raw"`, `"""` multi-line `"""` |
| others | `true`, `false`, `null` |
| collections | `[1, 2]`, `["k": 1]`, `[:]`, `(1, "a")`, `[1..5]`, `[..a, 5]` |

Escapes: `\n \t \r \0 \" \' \\ \$ \u{hex}`. They work the same in a `"""` text block; `\\u{48}` there stays the
six characters, and a number that is not a character is a compile error with its line and column.

Numbers at the edges:

- An exponent is `e` or `E`, an optional sign and digits, and makes a `Float`. A literal too large for a
  `Float` is refused, and so is one with digits other than 0 that would become 0. Subnormal values are
  kept. A `Decimal` takes no exponent.
- `-9223372036854775808` is the smallest `Int`.
- A number above the largest `Int`, up to `18446744073709551615`, is an `UnsignedInteger64` (front end
  written in Nawa).
- `Float(text)` reads back everything a `Float` is printed as, including `inf`, `-inf`, `NaN` and `-0.0`.
  Other spellings such as `Infinity` or `nan`, text too large, and text too small to be told from 0 give
  `null`.

## 2. Operators

From the loosest to the tightest:

| Level | Operators | Groups |
| --- | --- | --- |
| 1 | `\|>` | left |
| 2 | `or` | left |
| 3 | `and` | left |
| 4 | `not` | prefix |
| 5 | `== != < <= > >=`, `is` | one only: `a < b < c` is an error |
| 6 | `??` | right |
| 7 | `\|` | left |
| 8 | `^` | left |
| 9 | `&` | left |
| 10 | `<< >>` | left |
| 11 | `+ -` | left |
| 12 | `* / %` | left |
| 13 | `-x`, `~x`, `try` | prefix |
| 14 | `**` | right; `-2 ** 2` is `-4` |
| 15 | `.name`, `?.name`, `f(...)`, `a[...]` | left |

- Assignment is a statement, not an expression: `=`, `+= -= *= /= %= **= &= |= ^= <<= >>=`.
- `and` and `or` do not evaluate the right side when the left decides.
- Operands and arguments are evaluated from left to right.

`+x` is `x` itself and works on numbers only (`Int`, `ULong`, `Float`, `Decimal`); a class cannot declare it yet.

## 3. Statements

`var`, `const`, `let`, `auto`, `mut`, `immut`, assignment, call, `if / else if / else`, `while`,
`for ... in ... [step]`, `break`, `continue`, `return`, `match`, `try / catch`, `throw`, `defer`,
`assert`, `unsafe ... end`, `borrow [mut] x as v ... end`, and a local `function`.

Statements outside any function make up `main`; a program then must not declare `main` too.

## 4. Scopes, names and imports

- Every block has its own scope. An inner declaration may hide an outer one with the same name.
- A variable is visible from its declaration to the end of its block.
- Classes and functions of a file can be used before they appear.
- There is no overloading: two functions or members with one name are an error.
- Inside a method, a plain call `f()` names the global function `f`; members are reached through
  `self.`. A local variable holding a function hides a global function of the same name.
- `import Nawa.IO;` loads a library module; `import shop.Order;` loads `shop/Order.nw` relative to
  the main file; `as name` gives it a private name.

`private` before a top-level declaration keeps its name in its own file: [Private declarations](VISIBILITY.md).

## 5. Types

| Group | Types |
| --- | --- |
| Basic | `Int` (64-bit signed), `Float` (64-bit), `Bool`, `Char` (Unicode scalar), `String`, `Decimal` |
| Sized | `Byte`, `Int8`, `Short`, `Word`, `Int32`, `UnsignedInteger32`, `UnsignedInteger64`, `Float32` and [others](GUIDE.md#24-other-types) |
| Collections | `Array of T`, `Array of T[sizes]`, `List`, `Map of (K, V)`, `Set of T`, `Tuple of (A, B)` |
| User | `class`, `record`, `struct`, `interface`, `enum` |
| Functions | `function(A, B) as R` |
| Special | `Any`, `T?`, `Void` |
| Memory | `OwnedBuffer of T`, `View of T`, `MutableView of T`; `Pointer`, `RawPointer`, `Slice`, `ForeignSlice`; `Nawa.FFI` (native only) |

- **Static and strong:** every variable has one type, known at compile time.
- **No implicit conversions.** `Int` is not turned into `Float`. Write `Float(x)`, `Int(x)`,
  `String(x)`, `Decimal(x)`. The exceptions: `Int` works with `Decimal` in arithmetic, and a value
  fits where a wider type is expected (`T` into `T?` or `Any`, a class into its parent or interface).
- `Int(text)` and `Float(text)` give `null` when the text is not a number.
- **Any** holds every value. Getting the value out needs `is`, which narrows the type.
- **Nullable:** only `T?` accepts `null`. A check narrows locals and parameters.
- **Inference:** `var`, `const`, `let` and `auto` take the type from a value; see
  [Variables](VARIABLE-SYSTEM.md).
- **Unknown** is not a type and not a value: it marks "no value yet" during compilation.
- **Run-time checks:** integer overflow, division by zero, shift counts, index bounds, ranges of
  sized types, and contracts. They stop the program and cannot be caught.
- **Generics** are made into one copy per set of types. Constraints: `as Comparable`, `as Number`,
  `as Iterable`, `as Stringifiable`,
  or a class or interface; several are joined with `and`.

```nawa
function main() as Void
    var a as Float = 1;
end
```

```error
expected Float, found Int
```

## 6. Variables

| Form | Assign again | Type |
| --- | --- | --- |
| `var x = v;` | yes | from the value or written |
| `const X = v;` | no | a single fixed value, not a collection |
| `let x` / `immut x` | once, now or later | from the value, the first assignment, or written |
| `auto x` | yes | from the first assignment |
| `mut x` | yes | `Any` when not written |

`let` and `const` restrict the **binding**, not the object it refers to. Reading a variable that may
have no value is a compile error. Full rules: [Variables](VARIABLE-SYSTEM.md).

```nawa
import Nawa.IO;

let limit;
if 2 > 1 then
    limit = 10;
else
    limit = 20;
end
let items as Array of Int = [1];
items.add(limit);
echo! items;
```

```text
[1, 10]
```

## 7. Functions

```nawa fragment
function name of T(a as Int, b as String = "x", params rest as Array of T) as Int throws SomeError
    requires a > 0
    ensures result >= 0
    ...
end
```

- Parameters are passed by value; for objects and collections the value is a reference.
- Arguments may be named (`f(b = "y", a = 1)`). Parameters with defaults come last. Defaults are
  evaluated at the call.
- `mut`, `immut`, `by value`, `by reference` / `ref`: see [Parameters](PARAMETER-SYSTEM.md).
- `take` and `borrow` / `borrow mut` pass owned buffers: see [Ownership](OWNERSHIP.md).
- `extend String`, `extend Array of T` add functions to those types; `extend function` is
  [experimental](FUNCTION-EXTENSIONS.md). `base(...)` calls the extended function.
- Visibility: class members are `public`, `private` or `protected`; top-level names are all visible
  to whoever imports the file.
- No overloading.

## 8. Objects

| Construct | Notes |
| --- | --- |
| `class` | Fields, methods, constructor (function named after the class, returns `Self`), `static` members, properties |
| Inheritance | One parent, marked `open`; methods `open` and `override`; `super` |
| `interface` | Many per class; may inherit, have default bodies and contracts |
| `abstract class` | Cannot be created |
| `record` | Fields set once; equality and printing by value |
| `struct` | Like a record; the holding variable may change a field (value semantics) |
| `enum` | Plain values (`as` a type) or cases with data |
| Encapsulation | Fields are written through `self` only, or through a property |

## 9. Control flow

`if`, `while`, `for` over ranges, arrays, maps and channels, `match` (statement or expression, must be
exhaustive), `break`, `continue`, `return`, `throw` / `try` / `catch`, and `defer` (runs at block end
on every normal or exceptional exit, last written first; not on fatal runtime errors). There is no
`goto`, no labelled `break`, and no ternary operator: use `match`.

## 10. Contracts

`requires`, `ensures` (with `result` and `old(...)`), `invariant`, and `assert`. A broken contract is
a fatal error. Contracts are checked in every build; there is no switch to remove them.
`requires`/`ensures` are not yet allowed on functions that own or borrow buffers.

## 11. Attributes and diagnostics

`@unused`, `@deprecated("message")`, `@suppress(...)`; `nawa --warnings` and
`--warnings-as-errors`. See [Attributes](ATTRIBUTES.md).

## 12. REPL limits

A later input cannot redefine a name. "Assign once" (`let`) is not remembered between inputs. `owned`
works inside functions only. See [REPL design](REPL-DESIGN.md).

An empty line gives an unfinished input up, except inside an open `"""` string or `/*` comment, where it
is part of the text. `:cancel` alone on a line drops an unfinished input; inside a string or comment write `::cancel` for a line
that reads `:cancel`.
