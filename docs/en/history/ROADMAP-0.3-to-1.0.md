# Nawa roadmap: from 0.3 to 1.0 (50 features)

> **Archived record.** Translated from the Arabic original on 30 December 2026. It is not current
> documentation; see [the archive index](README.md).

Status at the time: **approved**. Batch 1 is detailed in the [0.4 specification](SPEC-0.4.md).

## Decisions the plan rests on
- Nawa is a general-purpose language for programs and scripts.
- Old code must keep working.
- No external Rust libraries.
- Most effort goes to language features and the standard library.

## Phase 0: foundations (before any feature, not counted in the 50)
Without them the first new function could break working code.

| # | Foundation | Reason |
|---|---|---|
| A | A user's `extend` function wins over a library function of the same name | then `'trim' is already added to String` was an error, so any new function broke earlier code |
| B | Every new type is behind an `import`, and a user's class wins | a name like `Error` is always taken; no more of those |
| C | No new reserved words: `step`, `abstract`, `defer` and the like mean something only in their place | a variable named `type` or `defer` must keep working |
| D | A `tests/compat` folder of old programs and their output, compared by `cargo test` | the practical guarantee of compatibility |
| E | Fix line numbers in library errors | the message said `line 4000000013` |

## Definition of "a feature is done"
1. A written specification (syntax, edge cases, error messages), approved **before** the code.
2. Tests for success and for every error message.
3. Works in the REPL, in generics and in lambdas.
4. A GC stress test if it allocates.
5. An example in the guide, run by `cargo test`.
6. All compatibility programs still work, and CI passes on Windows and Ubuntu.
7. Its own commit.

## Batch 1 (0.4): text and numbers

| # | Feature | Form | Proposed decision |
|---|---|---|---|
| 1 | Reading a character and walking a string | `s[0]`, `for c in s` | characters not bytes, like `length`; strings are not changed |
| 2 | Slices | `a[1..3]`, `s[0..<2]` | a new copy; out of range is an error |
| 3 | Multi-line strings | `""" ... """` | common leading spaces are removed |
| 4 | Number forms | `1_000_000`, `0xFF`, `0b1010` | `_` only between digits |
| 5 | Bit operations | `&` `\|` `^` `~` `<<` `>>` | `Int` only; a shift over 63 is an error |
| 6 | Power | `2 ** 10` | negative exponent with `Int` is an error; overflow is an error |
| 7 | String functions | `indexOf` `startsWith` `endsWith` `replace` `repeat` | `indexOf` returns `Int?`, not `-1` |
| 8 | Formatting | `padLeft` `padRight` `toFixed` | `toFixed(2)` returns a string |
| 9 | `Char` functions | `isDigit` `isLetter` `code` `Char.from` | Unicode; a bad code gives `null` |
| 10 | `StringBuilder` | `import Nawa.Text;` | to build large text quickly |

## Batch 2 (0.5): expressions and collections

| # | Feature | Form | Proposed decision |
|---|---|---|---|
| 11 | `if` as an expression | `var x = if a then 1 else 2 end;` | `else` required |
| 12 | Step in `for` | `for i in 10..1 step -1 do` | step zero is an error |
| 13 | Walking a `Map` by pairs | `for (k, v) in m do` | insertion order |
| 14 | `throws` in function types | `function(Int) as Int throws E` | without `throws` it does not throw |
| 15 ✅ | Generic methods in a class | `function map of U(...)` | needed before 16 |
| 16 | Mapping and filtering | `map` `filter` `reduce` | a new array |
| 17 | Searching | `find` `any` `all` `count` `indexOf` | `find` returns `T?` |
| 18 | Ordering and joining | `insert` `reverse` `sortBy` `join` | `sortBy` is stable |
| 19 | `Map` and `List` functions | `entries` `merge` `getOr` | `merge` returns a copy |

## Batch 3 (0.6): large programs and the operating system

| # | Feature | Form | Proposed decision |
|---|---|---|---|
| 20 ✅ | Namespaces | `import shop.Order as o;`, `o.total()` | `import` without `as` is unchanged |
| 21 | Type alias | `type UserId = Int;` | another name, not a new type |
| 22 | Paths | `Nawa.Path` | `/` works on Windows |
| 23 ✅ | More files | `append` `exists` `delete` `lines` | failure returns `false` or `null` |
| 24 | Folders | `Directory.list` `create` | sorted by name |
| 25 | Environment | `Nawa.Env`: variables and exit code | |
| 26 ✅ | Running programs | `Nawa.Process` | arguments as an array, no shell |
| 27 | Printing | `Console.write`, `Console.error` | |

## Batch 4 (0.7): objects and contracts

| # | Feature | Form | Proposed decision |
|---|---|---|---|
| 28 ✅ | `abstract` | `abstract class Shape` | cannot be created |
| 29 ✅ | Default methods in interfaces | a method with a body | a clash of two interfaces is solved by hand |
| 30 ✅ | **Contracts on interfaces** | `requires` / `ensures` in `interface` | every implementer is bound |
| 31 | **Loop `invariant`** | `while c invariant x >= 0 do` | checked before every turn and after the last |
| 32 | Computed properties | `property area as Float => ...;` | read only, no parentheses |
| 33 | Basic interfaces | `import Nawa.Traits;` for printing, equality, comparison | optional, old behaviour unchanged |
| 34 | `Set of T` | `Nawa.Collections` | keeps insertion order |
| 35 | `Stack` and `Queue` | `Nawa.Collections` | written in Nawa |

## Batch 5 (0.8): type system

| # | Feature | Form | Proposed decision |
|---|---|---|---|
| 36 | Constraints on generics | `of T is Comparable` | creating `Box of T` in a generic function ✅ (`f of Int(x)`); constraints then still open |
| 37 | Generic interfaces | `interface Repo of T` | |
| 38 ✅ | **Types with cases and data** | `enum Shape define Circle(r as Float); ... end` | fixed values, exhaustive `match`, with `Result of T` and `try` |
| 39 ✅ | Destructuring in `match` | `case Circle(r) => ...;` | |
| 40 ✅ | `defer` | `defer file.close();` | runs on exit, also on error, in reverse order |
| 41 | Variable number of arguments | `function sum(n as Int...)` | last parameter only |

## Batch 6 (0.9): data and the outside world

| # | Feature | Form | Proposed decision |
|---|---|---|---|
| 42 | More maths | `floor` `ceil` `round`, trigonometry | |
| 43 | Random numbers | `Nawa.Random` | seeded for tests; **not for cryptography** |
| 44 | Time | `Nawa.Time`: `now` `sleep` | |
| 45 | Dates | formatting and arithmetic | UTC only: Rust without libraries does not know the time zone |
| 46 | JSON | `Nawa.Json` | result `Any?`, errors `throws JsonError` |
| 47 | CSV | `Nawa.Csv` | |
| 48 | TCP | `Nawa.Net` | one connection at a time |
| 49 | HTTP | small client and server | **no HTTPS** |
| 50 | Test tools | `Nawa.Test`: for example, that code throws | |

## Left out on purpose
| Item | Reason |
|---|---|
| Concurrency and `async` | needs a new GC and VM design and its own plan |
| HTTPS and databases | very hard without external libraries |
| Formatter, editor support, package manager | not the focus then; suggested after 1.0 |

## Way of working
For each batch: write the detailed specification; the owner approves or changes it; implement one
feature per commit; write a real program with the new features; report, then push and release with
approval. Because old code must keep working, any syntax once released stays, so trying it in a real
program **before** the release matters.

## Questions that were open for batch 1
1. `s[i]` by characters, not bytes (recommended: characters).
2. Bit operations as symbols `& | ^` or words (recommended: symbols).
3. `indexOf` returns `Int?` (recommended, to match null safety).
