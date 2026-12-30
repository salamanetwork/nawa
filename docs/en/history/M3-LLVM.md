# Milestone 3: `nawa build` for the first part of the language

> **Archived record.** Translated from the Arabic original on 30 December 2026. It is not current
> documentation; see [the archive index](README.md).

Status at the time: **M3 done** (3.0 to 3.5). [M4](M4.md) and [M5](M5.md) covered the rest, so the
scope table is history. Everything "inside" builds with exactly the VM's output; the runtime uses the
VM's `diagnostics.rs` and `numbers.rs`. Builds on [Foundations](FOUNDATIONS.md) and [NIR](../NIR.md).

## 1. Goal
`nawa build fib.nw` makes an executable whose output **matches** `nawa fib.nw`: printed text, error
message, stack lines and exit code.

## 2. Scope of M3

| Inside | Later |
|---|---|
| `Int`, `Float`, `Bool`, `UnsignedInteger64`, constrained types | `String` values and `Decimal` (M4) |
| conditions and loops (not `for` over a collection) | arrays and collections (M4) |
| functions, recursion, default values | classes and interfaces (M4) |
| `requires`, `ensures`, `assert` | `try`, lambdas, generics, `Any` (M5) |
| `echo!` of a number, `Bool` or constant string | string interpolation (M4) |

Anything outside stops the build with a message and line: `not supported by 'nawa build' yet: class`.
No partial output and no different behaviour.

## 3. The path
```
checker → NIR → verify ─┬─> bytecode ─> VM          (nawa file.nw)
                        └─> file.ll ─> clang ─> exe (nawa build)
                                        + nawa runtime
```
`src/llvm/` reads NIR only. A NIR register is an SSA value; a local is an `alloca`, which `-O2`
turns into a register. `opt T` for numbers is `{ i1, T }`.
`nawa build file.nw [-o name] [--emit-llvm] [--no-source]`.

## 4. Runtime
A small Rust library without crates in `runtime/`. `build.rs` builds it as a `staticlib` and embeds it
**inside** `nawa`, so the user has one file and needs `clang` only for `build`. In M3: printing, error
messages, stack lines, using the VM's code.

## 5. Errors
Overflow, division by zero, broken contract and out of range call the runtime, which prints and exits.
Arithmetic uses `llvm.sadd.with.overflow` and relatives. Each function records its name and current
line on a small stack: the source of stack lines, the 10,000-deep `stack overflow` limit, and in M4
the GC roots.

## 6. To settle in NIR
Mixing `Int` with `UnsignedInteger64` (the VM compares true values without an instruction). (M5) The
shared version of generics after 200 instances relies on one value shape, which is not true compiled.

## 7. Steps

| # | Content | Done when |
|---|---|---|
| 3.0 | empty `main`: generate and link | the program runs on Windows and Linux in CI |
| 3.1 | numbers, operations, `echo!` | same output, overflow errors included |
| 3.2 | conditions and loops | same output |
| 3.3 | functions and stack lines | `fib` and stack overflow match |
| 3.4 | contracts, `assert`, constrained types | same error messages |
| 3.5 | speed comparison and documentation | report VM against native |

## 8. Testing
Each program runs both ways and stdout, stderr and exit code are compared. Without `clang` locally
these tests are skipped with a message; CI requires it.

## 9. Decisions
LLVM 23.1 is installed in CI; `NAWA_CLANG` selects another. Source lines are embedded in the
executable; `--no-source` removes them.

## 10. Speed
Best of three, Linux, 2 CPUs, clang 18. Windows was not measured.

| Program (`bench/`) | VM | `nawa build` | Faster by about |
|---|---|---|---|
| `fib.nw`: calls | 0.66s | 0.015s | 44x |
| `loop.nw`: checked arithmetic | 12.0s | 0.34s | 35x |
| `primes.nw` | 41.1s | 0.51s | 80x |
| `float.nw` | 16.2s | 0.11s | 150x |

The executable is about 5 MB on Linux, mostly symbols; about 1 MB after `strip`.

## 11. Done differently from the design
Mixing `Int` with `UnsignedInteger64` needed no new instruction. A possibly negative `Int` stored
unchecked as `UnsignedInteger64` is refused by `nawa build`. The text types `AnsiCharacter`,
`WideCharacter`, `ShortString`, `AnsiString` moved to M4. `opt T` for numbers was not needed.
