# Nawa 0.4 specification: foundations, text and numbers

> **Archived record.** Translated from the Arabic original on 30 December 2026. It is not current
> documentation; see [the archive index](README.md).

Status at the time: **approved**, including `Decimal`.

## Foundations
- **A. User functions win.** If a user's `extend` has a function with the name of a library one and
  the type fits, the user's runs, without an error. Library code still sees library functions. A user
  `map` for `Array of Int` leaves `Array of String` with the library's. Defining the same function
  twice in user code stays an error.
- **B. New types are behind `import`.** A new type such as `StringBuilder` appears only after its
  `import`. A user's class, interface, enum or record of that name wins in the user's files. Names
  already reserved (`Error`, `Console`, language types) stay reserved, and no more are added.
- **C. No new reserved words.** `step`, `abstract`, `defer`, `property`, `variant` and `type` mean
  something only in their place and stay usable as variable names.
- **D. Compatibility tests.** `tests/compat/x.nw` with `x.out`, run and compared by `cargo test`,
  starting from 0.3 examples and guide programs. An `.out` changes only to fix a bug, with the reason
  in the commit message.
- **E. Library line numbers.** `line 4000000013` becomes `Nawa.Core:13`.

## Batch 1 features

### 1. Characters of a string
```
var s = "نوى";
echo! s[0];          // ن
for c in s do echo! c; end
```
`s[i]` is a `Char`, counted in Unicode characters like `length` (a diacritic counts alone). Out of
range is a run-time error. `s[0] = 'x';` is a compile error: `a String cannot be changed`.
**Performance:** `for c in s` walks the string once; `s[i]` costs more as `i` grows, and the guide
recommends `for`.

### 2. Slices
```
var a = [1, 2, 3, 4];
a[1..2]        // [2, 3]
a[0..<0]       // []
"Nawa"[1..3]   // "awa"
```
On `Array`, `List` and `String`. `..` includes the end and `..<` does not, as in `for`. A new copy;
objects inside are shared. The start is from 0 to `length`, the excluded end from the start to
`length`, else `slice 2..9 is out of range (length 4)`. A slice cannot be assigned to. `a[1..]` is
not in 0.4 and can be added later.

### 3. Multi-line strings
```
var text = """
    first line
      second line
    """;
```
A newline must follow the opening `"""`, and the closing one stands alone on its line. **The space
before the closing `"""`** is removed from every line; a line with less is an error. The last newline
is not part of the string. `\n` and `${...}` work. Windows line ends become `\n`.

### 4. Number forms
`1_000_000`, `0xFF`, `0b1010`, `1_000.5`. `_` only between digits (`1__0`, `1_`, `0x_1` are errors).
Lower-case prefix. A value above `Int` is `integer is too large`.

### 5. Bit operations
`&` `|` `^` `~` `<<` `>>` and `&=` `|=` `^=` `<<=` `>>=`, on `Int` only. `>>` keeps the sign; bits
shifted out by `<<` are lost. A shift below 0 or above 63 is an error.

### 6. Power
`**` and `**=`. `Int ** Int` is `Int`; a negative exponent and overflow are errors; `0 ** 0 == 1`.
`Float ** Float` is `Float`. Right to left: `2 ** 3 ** 2 == 512`; `-2 ** 2 == -4`.

**Precedence**, weakest first: `or`, `and`, `not`, comparisons and `is`, `??`, `|`, `^`, `&`,
`<<` `>>`, `+` `-`, `*` `/` `%`, unary `-` and `~`, `**`. So `x & 1 == 0` is `(x & 1) == 0`, unlike C.

### 7. String functions

| Function | Result | Edge cases |
|---|---|---|
| `indexOf(part)` | `Int?` | `null` when absent; empty part gives 0 |
| `startsWith(part)`, `endsWith(part)` | `Bool` | |
| `replace(old, new)` | `String` | every occurrence; empty `old` is an error |
| `repeat(count)` | `String` | 0 gives empty; negative is an error; over 100 million bytes is an error |

### 8. Formatting

| Function | Example | Notes |
|---|---|---|
| `padLeft(width, fill)` | `"7".padLeft(3, '0')` gives `"007"` | `fill` optional (space); longer text is not cut |
| `padRight(width, fill)` | `"a".padRight(3)` | same rules |
| `toFixed(digits)` | `2.5.toFixed(2)` gives `"2.50"` | on `Float`, 0 to 17 |

`toFixed` rounds the actual binary value, so `2.675.toFixed(2)` is `"2.67"`. **Not for money.**

### 9. `Char` functions

| Function | Behaviour |
|---|---|
| `c.isDigit()` | `0` to `9` only, to match `Int(...)` |
| `c.isLetter()` | any Unicode letter, Arabic included |
| `c.code()` | the character's number, `Int` |
| `Char.from(code)` | `Char?`, `null` if not a character |

### 10. `StringBuilder`
```
import Nawa.Text;

var out = new StringBuilder();
out.add("total: ");
out.add(5);
out.addLine("!");
echo! out.toString();
```
`add(value)`, `addLine(value)`, `toString()`, `clear()`, `length`. `add` takes anything `echo!` takes.

### 11. `Decimal`
```
var price = 19.99d;
var total = price * Decimal(3);        // 59.97
echo! (total / 7d).round(2);           // 8.57
```
- A basic type without `import` (an exception to B); `import Nawa.Decimal;` is still accepted.
- Written as a number followed by `d`: `5d`, `1_000.50d`.
- `Decimal(x)`: from `Int` gives `Decimal`, from `String` gives `Decimal?`. **No conversion from
  `Float`.**
- `+ - * %` are exact. `/` rounds to 16 places (half to even) and drops extra zeros.
- `Int` mixes with it in arithmetic, compound assignment and comparisons, giving `Decimal`.
  `var x as Decimal = 5;` is still an error (write `5d`). `Float` does not mix without conversion.
- `round(places)` rounds half away from zero; also `toFixed` and `abs`.
- The number of places is kept: `19.90d` prints `19.90`, and `1.50d == 1.5d`.
- About 38 digits and 28 decimal places; beyond that, `Decimal overflow`.
- A user class or function named `Decimal` wins.

## Types added during implementation
- Basic: `Integer`, `Double`, `Boolean`, `Character` (other names), `Byte`, and `Set of T`.
- Behind `import Nawa.Types.*;`: constrained types, `UnsignedInteger64`, `Float32`.
- Leaving the range is an error at the store; arithmetic of a constrained type with `Int` gives `Int`.

## Two changes from the plan
1. `isDigit` became `0` to `9` only, not any Unicode digit.
2. Multi-line strings remove the closing line's indentation, not the common one.

## Order of work
Foundations first (A to E), then 4, 5, 6, 1, 2, 3, 7, 9, 8, 10, and `Decimal` last. 8 and 9 need
`extend` to work with `Float` and `Char` inside the library.
