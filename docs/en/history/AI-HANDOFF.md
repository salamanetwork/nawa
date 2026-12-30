# AI hand-off: the NAWA language project

> **Archived:** a historical record that is not updated and may describe old behaviour. Current documents are in the [index](../INDEX.md). English counterpart of [the Arabic original](../../ar/AI-HANDOFF.md).

This file was written for an advisor (AI or human) **who had not seen the project before**: read all of it before proposing anything.
Status: release `0.5.0`, December 2026. Repository: `github.com/salamanetwork/nawa` (if you cannot open it, rely on this file).

## 0. What was asked of the advisor

The project owner wanted **a second opinion** before any strategic decision. The biggest fear: **that the language becomes more complex than needed**, or that a decision turns out wrong later.

- Criticize the decisions and suggestions below, including Claude's.
- For each suggestion give: the benefit, the cost in complexity, what may break, and whether it can wait.
- Say also **what not to do**, and what should be removed or frozen.
- If information is missing, ask for it instead of assuming.
- The requested answer format is at the end.

## Last update: NAWA Systems (29 December 2026)

- **The NAWA front end (`selfhost/`) became the main one** of `nawa` (running, tests, REPL and build). The Rust front end became legacy and stage 0 (`--legacy-front`) and gets no new features. The sections below were written before this.
- Implemented: `native record`, pointers and `Slice`, `unsafe`, manual memory, `--check-memory` and FFI through the C ABI. For built programs only, on x86-64.
- Pointer design: not inside the checker. `selfhost/Pointers.nw` writes for each type a `record` in NAWA holding the address; reads and writes are natives that become one LLVM instruction.
- Limits: creating a pointer allocates a GC object; no `addressOf` for a local variable; no structs by value, callbacks or strings directly in FFI.
- Requirements postponed to independence: freestanding, export through the C ABI, object files, a runtime in NAWA, an independent GC, a native back end and a linker.
- Details: [Systems](../SYSTEMS.md).

## 1. Goal and constraints

| Item | Details |
|---|---|
| Goal | a general language for programs and scripts, **for personal use**, not for the public |
| Ambition | the owner writes all their programs in it and needs no other language. Their work is in networking, mostly on Windows |
| Execution | interpreted by default, compiled on request |
| Bootstrapping | the language writes its own compiler (achieved) |
| Constraint 1 | **no external Rust libraries** |
| Constraint 2 | old code keeps working |
| Constraint 3 | the language does not become complex |
| Constraint 4 | strong documentation, and many comments in simple English in the code |

## 2. An important fact about how it is developed

- Almost all the code was written by an AI (Claude), with the owner directing and approving.
- The whole git history was **two days** (27 and 28 December 2026), more than 180 commits.
- Size: about 27,000 lines of Rust (with tests), 20,000 lines of NAWA (the compiler) and 1,400 lines of library.
- **No** large real program had been written in it for actual use, and there was no full human review of the code.
- The owner said they needed to understand what had been built. This weighs on any decision that adds complexity.

## 3. Architecture

```
source → loader → lexer → parser → macro expand → generics/desugar → type checker → NIR
NIR → bytecode → VM                        (nawa file.nw)
NIR → LLVM IR (text) → clang + runtime     (nawa build / nawac)
```

| Part | State |
|---|---|
| Rust compiler | the main one then: VM, REPL, `nawa test`, `nawa build` |
| NAWA compiler (`selfhost/`) | down to LLVM IR, and builds itself (stage2 = stage3 byte for byte). Command `nawac` |
| Runtime and GC | in Rust: mark-and-sweep with a shadow stack, one thread |
| External dependency | `clang` from LLVM 23.1, for native programs only |
| Tests | about 200, with CI on Windows and Linux (25 to 30 minutes) |

## 4. What the language had

| Area | Features |
|---|---|
| Types | static with inference. `Int` `Float` `Bool` `Char` `String` `Decimal`, and ranged types (`Byte` `Word` `Int32` `UnsignedInteger64` ...) |
| Safety | null safety (`T?`), overflow is an error, array bounds are checked |
| Contracts (the identity) | `requires` `ensures` `invariant` `old()` `result` `assert` |
| OOP | `class`, `open`/`override`, `abstract`, `interface` (with bodies and contracts), `property`, `private`/`protected` |
| Data | `record`, `struct`, `enum` (with data), `Tuple` |
| Collections | `Array of T`, `List`, `Map of (K,V)`, `Set of T` |
| Functions | defaults, named arguments, `params`, lambdas and closures, local functions, `of T` with constraints, `\|>` and `compose`, `extend` |
| Errors | `throws`, `try/catch`, `Result of T`, `T?`, `defer` |
| Expressions | `match` with patterns and guards, slices, ranges, string interpolation |
| Other | hygienic macros, namespaces (`import a.b as c`), green threads (`spawn`, `Channel`), `test` blocks |
| Library | IO, Math, File, Directory, Path, Env, Process, Time, Random, Json, Text, Event |

### Example

```
import Nawa.IO;

record Device(name as String, ports as Int);

function busy(all as Array of Device) as Array of Device
    requires all.length > 0

    return all.filter(function(d) => d.ports > 24);
end

function main() as Void
    for d in busy([new Device("sw1", 48), new Device("r1", 4)]) do
        echo! "${d.name}: ${d.ports}";
    end
end
```

## 5. Shortcomings (tried on 0.5.0)

### 5.1 Standard library: the biggest obstacle to real use

| Missing | Effect |
|---|---|
| networking (TCP/UDP/HTTP) | no real networking tool at all |
| regular expressions | analysing logs and configurations is very hard |
| CSV | reports and tables |
| date and time (formatting and arithmetic) | only `now` and `sleep` |
| `Math.floor` `ceil` `round` and trigonometry | `Math` had only `abs` `min` `max` `sqrt` `approxEqual` |
| `lastIndexOf` and `format` for strings | |
| `sum` and `groupBy` for arrays | |
| `Console.write` (without a new line) and reading all input | command-line tools |
| databases and HTTPS | hard without external libraries |

### 5.2 The language itself

| Shortcoming | Note |
|---|---|
| no function overloading | the first idea ordered functions by `less`/`default`; not implemented |
| no `if` as an expression, no ternary | use `match` |
| no generic interface (`interface Repo of T`) | |
| no static method in an interface | |
| no `finally` | on purpose; use `defer` |
| no `let` (a constant local) | |
| comparing arrays with `==` is refused | |
| a record cannot be a `Map` key or be unpacked with `var (a, b)` | |
| no changed copy of a record (`with`) | |
| no labeled break and no loop `invariant` | the latter fits the identity of contracts |
| a `null` check narrows a local variable only, not a field | |
| a lambda or task (`spawn`) cannot let `throws` out | the function type has no error types |
| no implicit conversion from `Int` to `Float` | on purpose |
| arrays are passed by reference | an object can be changed from outside |
| no FFI (calling C or system libraries) | every new ability had to be written in the runtime in Rust |

### 5.3 Compiler and structure (technical debt)

| Problem | Effect |
|---|---|
| **two compilers**: every feature written twice | the largest cost of any further development |
| the checker produces no typed tree; it records side notes (by node address in Rust, by statement text in NAWA) | fragile; complicates adding a back end or tools |
| `nawac` had no `test` or REPL and compiled more slowly (the compiler itself 27s against 19s) | |
| the runtime in Rust | the language is not fully independent |
| green threads on one core | no parallelism; adding it needs a new GC |
| no package system or library versions | |

### 5.4 Tools

No formatter, no LSP or syntax highlighting, no debugger, no profiler, no installer or ready binaries (Rust is needed to build).

## 6. Things to watch

1. **Compatibility:** any syntax that settles stays. It was still 0.x, the last good time for breaking changes (if the owner agreed to relax compatibility).
2. **Complexity:** three ways for errors (`throws`, `Result`, `T?`) and many data types (`class` `record` `struct` `enum` `Tuple` `List` `Any`). Are all needed?
3. **Speed of growth:** features were added faster than they were used. A wrong design may not have shown yet.
4. **Code review:** the same AI wrote the code and the tests. Comparing the compilers catches their differences, not a mistake present in both.
5. **Documentation:** may lag behind the code; the marks in `docs/ROADMAP.md`, for example, were not up to date.

## 7. Decisions that were needed

Claude's opinion was written to be criticized. **It was not a decision taken.**

| # | Question | Choices | Claude's opinion |
|---|---|---|---|
| D1 | Next priority? | (a) language features (b) library for real use (c) tools (d) stabilising and review | b with d: a real program shows what is missing |
| D2 | The two compilers? | (a) both in parallel (b) NAWA main, Rust frozen (c) Rust main, NAWA frozen where it is | c for a while, until the language settles. Downside: bootstrapping lags |
| D3 | Networking and regex: how? | (a) in the Rust runtime without crates (b) FFI to the system (c) an external library (breaks constraint 1) | a for TCP, and a small regex in NAWA. FFI is a separate, larger decision |
| D4 | Unify error handling? | (a) as it is (b) a clear guide to when each is used (c) remove one | b |
| D5 | Parallelism on several cores? | (a) no (b) processes (c) real threads | a for now |
| D6 | Runtime in NAWA? | (a) soon (b) later | b |
| D7 | Compatibility with old code? | (a) strict from now (b) changes allowed until 1.0 | b, since the only user is the owner |

## 8. Questions for the advisor

1. Is the priority order in D1 right? If not, what are your first five steps?
2. For D2: how to keep bootstrapping without paying for every feature twice?
3. Which current feature should **not have been made**, or should be merged with another?
4. Which shortcomings in 5.2 must be solved before 1.0, and which left?
5. The checker's typed tree: fix now or later, and how without a large rewrite?
6. Is FFI worth it, and what is its simplest safe design with a GC?
7. What is the most dangerous design decision taken, that we may regret?
8. What first real networking program would you suggest to test the language with what it has?

## 9. Requested answer format

So that the answer can be passed to Claude and acted on:

1. **Overall judgement** in five lines.
2. **Decision table** D1 to D7: your choice, whether you agree with Claude, and why.
3. **A five-step plan** in order, each with a "done when..." criterion.
4. **A "do not do" list.**
5. **Risks** not mentioned here.
