# The story and the timeline

> **Archived:** a historical record that is not updated and may describe old behaviour. Current documents are in the [index](../INDEX.md). English counterpart of [the Arabic original](../../ar/1-story.md).

## NAWA in two lines

**NAWA** is a statically typed, object-oriented programming language whose identity is **Programming by Contract**.
It has a compiler written in Rust with no external libraries, and a second compiler **written in NAWA itself** that can build itself.

## How the idea started

It began with code samples written by hand before any compiler existed (`package org.nawa-lang...`): blocks closed with `end`,
types written with `as`, `echo!` as a macro, `requires` / `ensures` contracts, `enum`, `interface` and inheritance.

The samples became specification v0.1 with a small core, and the first decisions were taken:

| Decision | Why it matters now |
|---|---|
| `echo!` is a macro, so macros exist from the first version | the `Nawa.IO` library is written in NAWA |
| an interpreter with a VM and a GC | experiments were fast from the first day |
| implementation in Rust | with no external libraries at all |
| `while` and `for` take `do` | one shape for blocks |

**An idea from the first samples that was never implemented:** ordering functions with the same signature by `less` / `default`.
The language has no function overloading today (`'f' is defined twice`).

## The map

```mermaid
flowchart TD
    A["The idea: code samples and specification v0.1"] --> B["Nawa 0.1: interpreter in Rust"]
    B --> C["0.2, 0.3, 0.4: features, library and types"]
    C --> D["M1 and M2: the NIR intermediate representation"]
    D --> E["M3, M4, M5: native programs through LLVM"]
    E --> F["M6: enums with data, OOP, JSON and advanced functions"]
    F --> G["green threads"]
    G --> H["Bootstrapping: the compiler is written in NAWA"]
    H --> I["The compiler builds itself"]
    I --> J["nawac: one command from a file to a program"]
```

## Events in order

Dates come from the git history of the repository (year 2026).

### 27 December: from 0.1 to 0.4

| Step | What happened | Why |
|---|---|---|
| Nawa 0.1 | first publication on GitHub: lexer, parser, type checker, VM and GC | the starting point |
| Error messages | they show the source line of the mistake | to see where it is |
| Null safety | only `String?` accepts `null` | prevents the most common class of errors |
| Batches 1 and 2 | `??`, `?.`, `for`, string and array functions, `File` | comfort in writing |
| Standard library | `Console`, `Math`, `File` and `echo!` moved to a library written in NAWA | the language should not be hard-coded |
| Types | `extend`, `Any`, `List`, `Tuple`, `record`, `Map` | |
| A whole language | generics, lambdas, `try/catch/throws`, `test`, stack traces and a REPL | |
| 0.2.0 and 0.3.0 | a language guide with tested examples, `throws` with named types | |
| 0.4.0 | strings, numbers, `Decimal`, `Set` and bounded types | a point to return to before the native compiler |

### 27 December: the native compiler

| Milestone | What was done | Why |
|---|---|---|
| M1 | string performance, and a behaviour specification (`SEMANTICS.md`) | a compiler written in NAWA needs fast strings |
| M2 | **NIR**: a typed intermediate representation; the old compiler was removed | one back end to think about instead of two |
| M3 | `nawa build`: numbers, conditions and functions through LLVM | the first native program |
| M4 | runtime, GC, classes and collections | |
| M5 | **the whole** language in `nawa build` | both ways behave the same |
| M6 | `enum` with data, `Result`, namespaces, `struct` and binary files | tools a compiler needs |
| After | safety fixes, properties, `Nawa.Json`, advanced functions, ranges | |
| Green threads | `spawn`, `Task` and `Channel` | simple concurrency |

### 27 and 28 December: bootstrapping (the language writes itself)

| Order | The part written in NAWA |
|---|---|
| 1 | lexer |
| 2 | parser (expressions, then statements, then declarations) |
| 3 | loader and macro expansion |
| 4 | type names, generics and desugaring |
| 5 | type checker |
| 6 | NIR lowering, feature by feature |
| 7 | the compiler could lower **its own code** to NIR |
| 8 | a safety and error review before LLVM |
| 9 | writing LLVM IR: numbers, then strings and GC, then the whole language |
| 10 | **full bootstrapping** and a test for it |
| 11 | `nawac` and `nawa setup` |
| 12 | making the compiler faster |
| 13 | **release 0.5.0** |

## What is in 0.5.0

Everything done after 0.4.0: native programs through LLVM, green threads, OOP and JSON, the compiler written in NAWA that builds itself, and `nawac`.

## Size at that time

| Part | Lines, about |
|---|---|
| Rust (`src/` and `runtime/`, with tests) | 27,000 |
| The compiler written in NAWA (`selfhost/`) | 20,000 |
| Standard library (`lib/Nawa/`) | 1,400 |
