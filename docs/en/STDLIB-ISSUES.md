# Standard library findings: the issue matrix

[English](STDLIB-ISSUES.md) | [العربية](../ar/STDLIB-ISSUES.md)

The 25 findings reported from library work, each reproduced again with a small program on the
compiler of commit `1e29c2f` (the findings were first made on `c058b00`). The evidence column says
what was seen then; items marked "this milestone" have changed since.

| # | finding | class | evidence | milestone |
| --- | --- | --- | --- | --- |
| 1 | Static members of a generic class | Architectural limitation | `Box of Int.make()` → `'Box' is not a generic function` | M4 |
| 2 | String conversion of generic values | Supported but misunderstood | `"${x}"` works for generic `x`; `String(record)` is refused | M4 |
| 3 | Private access across instantiations | Architectural limitation | `Box of String` reading `Box of Int`.v → private | M4 |
| 4 | Safe indexed access | Architectural limitation | `a[5]` is fatal by design; no `getOrNull` | M5 |
| 5 | Checked arithmetic | Architectural limitation | overflow is fatal by design; no checked API | M3 |
| 6 | Structural collection equality | Architectural limitation | `[1,2] == [1,2]` is refused | M5 |
| 7 | Float keys and sets | Fixed: one zero, `NaN` refused (EQUALITY.md) | `Float cannot be a Map key` | M5 |
| 8 | Generic functions and comparators | Already fixed | callbacks work; some `T` must still be written | M2/M4 |
| 9 | Checked `Any` extraction and equality | Supported but misunderstood | `!=` in `requires` works; `x as Int` does not exist | M3 |
| 10 | Operator overloading | Architectural limitation | `a + a` on a record is refused | M7 |
| 11 | Scientific notation and Float round trip | Confirmed defect | literal `1.5e10` is a parse error; `Float("inf")`, `"NaN"` are null | M3 |
| 12 | `result` is reserved | Intentional | names the returned value in `ensures` | - |
| 13 | Contract syntax and field names | Intentional | `self.x` is required; a `;` after a clause gives a poor message | M3 |
| 14 | Throwing validated constructors | Supported but misunderstood | `throws` works on a constructor | - |
| 15 | Nullable Map access | Supported but misunderstood | `m[k] ?? d` works | - |
| 16 | Incubation imports | Already fixed | `--module-path` (this milestone) | M1 |
| 17 | Pinned compiler distribution | Already fixed | `BUILD-INFO.txt`, `SHA256SUMS` (this milestone) | M1 |
| 18 | Official namespace and collections | Intentional | official names win over a module path | M1 |
| 19 | Constructor overloading | Architectural limitation | `duplicate member` | M5 |
| 20 | Private mutation of another instance | Intentional | read allowed, write refused: `only the owner can change this` | - |
| 21 | String and Char operations | Supported but misunderstood | `c.code()`, `Char.from(n)`, `'a'` literals work | - |
| 22 | Math and trigonometry | Architectural limitation | no `sin`, `cos`, `atan2`, ... | M3 |
| 23 | Imported class constants | Already fixed | works for local and official modules | - |
| 24 | `of` is reserved | Intentional | generic syntax | - |
| 25 | Minimum signed integer literal | Confirmed defect | `-9223372036854775808` and UInt64 above Int64 max: `integer is too large` | M3 |


## Changed since the table (M3)

| # | now |
| --- | --- |
| 5 | `Math.checkedAdd`, `checkedSub`, `checkedMul`, `checkedDiv`, `checkedNeg`, `checkedToInt` give `Int?` |
| 9 | Extraction is by narrowing: `if x is Int then` makes `x` an `Int` inside. There is no cast |
| 11 | Exponent literals; `Float(text)` reads back everything a `Float` is printed as |
| 13 | A `;` after a contract clause is accepted. `self.x` is still required |
| 22 | `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2`, `isNaN`, `isInfinite`, `isFinite` |
| 25 | The smallest `Int` is written as it is; numbers above the largest `Int` are `UnsignedInteger64` (front end written in Nawa) |

## Changed since the table (M4, M5)

| # | now |
| --- | --- |
| 1 | Static members of a generic class work: `Box of Int.make()` |
| 3 | Code of a generic class reads private members of its other instantiations |
| 4 | `getOr`, `getOrNull`, `tryGet`, `removeAtOrNull` |
| 10 | `operator` in classes and records (OPERATORS-RFC.md) |
