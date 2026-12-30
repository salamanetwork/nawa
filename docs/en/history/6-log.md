# Change log: behind the scenes

> **Archived:** a historical record that is not updated and may describe old behaviour. Current documents are in the [index](../INDEX.md). English counterpart of [the Arabic original](../../ar/6-log.md).

It was updated after every step of work. Newest first.

## 30 December 2026: documentation in two languages

- English is the reference (`docs/en/`) and every page has an Arabic counterpart (`docs/ar/`), starting from the [index](../INDEX.md).
- `tools/check_docs.py` checks links and the pairing of the two languages, runs the examples, and runs in CI.

## 30 December 2026: phase 3 (ownership)

- `owned Buffer of T(n)`, `move`, `take`, `return move`, and automatic release on every exit, on the VM and native.
- `Memory.owned()` counts live buffers.
- What cannot be proved was refused for the time being: the list and decisions are in [Ownership](../OWNERSHIP.md).

## 30 December 2026: phase 1 of the ownership and arrays plan

- `elementSize` and `dataByteSize` for rectangular arrays of fixed-size items (a logical size, the same on the VM and native).
- `m.reshape(...)`: an independent copy; the rank comes from the number of sizes.
- A literal for a rectangular array at declaration, and `echo!(m)` and `"${m}"`.
- Details in [Arrays](../ARRAYS.md).

## 30 December 2026

- `row(i)`, `column(j)` and `transpose()` for two-dimensional rectangular arrays.
- A first limited form of `extend function` with `base`: the original has priority. See [Function extensions](../FUNCTION-EXTENSIONS.md).
- `;` became optional at the end of a line, without changing the meaning of older code. See [Optional semicolons](../OPTIONAL-SEMICOLONS.md).
- A warning system (`--warnings`, NW001 and NW002) and `@unused`, `@deprecated`, `@suppress`. See [Attributes](../ATTRIBUTES.md).
- `mut`, `immut` and `by reference` parameters with `ref` at the call, and `params` in class methods, constructors and interfaces. See [Parameters](../PARAMETER-SYSTEM.md).
- `let`, `immut`, `auto`, `mut` and `Unknown` were implemented, with definite assignment on every path. See [Variables](../VARIABLE-SYSTEM.md). `var` and `const` are unchanged.

## 29 December 2026

- An `unused_mut` warning on Windows was fixed, and CI now fails on any Rust warning.
- Every argument of `nawa_rt_show` became a GC root.
- Compact arrays at their real width: 1, 2, 4 and 8 bytes. Module version 5. 16 million `Byte`: from 157 MB to 18 MB.

### Compact array storage
- An `Int` array took 8 bytes per item instead of 16, and `Bool` 1. Numbers in [Arrays](../ARRAYS.md).
- The bounds check of rectangular arrays became two comparisons in the code instead of a runtime call.
- Programs could no longer call the internal constructor and `requireInside`.

### Documents for the next batches
- Variables, parameters, function extensions, attributes and semicolons; the ownership RFC was updated.

### Rectangular arrays and `with rank`
- `var m as Array of Int[10, 20];` and `m[2, 5] = 100;`, and the type `Array with rank 2 of Int`, ranks 1 to 64.
- Written in NAWA (`selfhost/Grids.nw`): a generic class per rank; the only runtime addition is one bounds-check function.
- The same output and error messages on the VM and native. Rules and status in [Arrays](../ARRAYS.md).

### Systems Foundation fixes
- Two fixed stack slots for GC roots while boxing, more tests, and a `Target` layer for sizes and alignment.

## 28 December 2026

### The module: statics and `test` blocks
- With this every program of the project was accepted and matched.
- Fixed a VM panic found by the damaged-file test: an `is` check for an interface no class implements.

### The module: exceptions
- `throw`, `try` / `catch`, `defer`, and the same report of an uncaught error.

### The module: classes, records and interfaces (version 2)
- With invariants and tasks, with the same output and messages as `nawa`.
- The VM returns an error instead of crashing when the bytecode does not match its classes.

### The module: tuples and functions as values
- They are written, read and verified, with the same output and messages as `nawa`.

### Hardening the NIR module reader
- `read`, then `check`, then `bytecode`; limits on sizes; the signature of every native function checked.
- A file could name any path, which was then read and shown in an error message. Only `.nw` now.
- Details and safety limits in [NIR module](../NIR-MODULE.md).

### Release 0.5.0
- The version became `0.5.0` with the tag `v0.5.0`: a fixed point to return to for everything after 0.4.0.

### `nawac` error messages became like `nawa`'s
- **Before:** `error 2:18: expected an expression`. **After:** the file name, the source line and a mark under the mistake.
- Done in `selfhost/Report.nw`; the same message letter for letter on all the error programs (with BOM, CRLF and tabs).
- **Known difference:** for a missing imported file `nawa` adds the operating system's reason and `nawac` does not.

### `nawac --fast` and a stack bug
- `nawac --fast` compiles without optimization: the compiler itself from 27.8s to 11.4s, with the same output as the VM on 213 programs.
- **An old bug found while testing:** a function with many variables and deep recursion crashed with a segfault in native programs (from both compilers) instead of `stack overflow`. `--fast` would have made it easy (15 variables were enough).
- **Fix:** on Linux the program raises its own stack limit to 64 MB at start; on Windows 64 MB are reserved at link time.
- **Left:** inside tasks (`spawn`) the stack was 16 MB.

### This documentation
- The `docs/ar/` folder and a PDF of it were made.
- The examples of the feature chapter became part of `cargo test`.
- Old sentences in `README.md` and `docs/GUIDE.md` saying that existing features did not exist were fixed.

### Making the compiler written in NAWA faster (`63bd801`)
- **Problem:** `nawac` compiled more slowly than `nawa build`.
- **Cause:** it wrote every expression as text (with the statement's text) to look it up in a table that was mostly empty.
- **Fix:** it records which statements have entries and writes the text only inside them.
- **Result:** the NAWA part about 20% faster, with the same output on 518 files.
- **Tried and not done:** changing when the GC runs. A small gain for much more memory.

### `nawac` and `nawa setup` (`c93baf5`, `327c73e`)
- One command from a `.nw` file to a program.
- It runs `clang` itself and does not need `nawa` while compiling.

### Bootstrapping and LLVM (`155f8ea`, `7ee9154`)
- The compiler written in NAWA could build the whole language, and itself.
- Its time to build itself fell from 42s to 9s: it wrote the whole statement's text with every expression.
- Bugs found and fixed: lambdas on one line got the same name, library functions were not compiled, and wrong line numbers in contract errors.
- A test file (`note.txt`) was committed by mistake from a test run and removed from `tests/all_features`; a copy stayed at the root of the repository. (That copy was removed on 30 December 2026.)

## After 0.5.0: the first batch

### The deep-recursion crash
- **Problem:** a native program only counted calls (10,000). A large function inside `spawn` (16 MB stack) crashed with a segfault, especially with `--fast`.
- **Fix:** every call also checks the space left on the stack. It reports `stack overflow`, in scripts and tasks, in both compilers.
- **Left:** one function needing more than half a megabyte of stack could pass the check (never met).

### Tests with results written by hand
- `tests/baseline/`: each program with its expected output, on the VM and native, not relying on comparing the compilers.
- The return point is recorded in [Baseline](BASELINE.md).

### NetAudit: the reference application
- `examples/netaudit/`: checks network configuration files and produces JSON; tested on the VM and native in `cargo test`.
- With no change to the language. It showed that `var s as Set of String = [];` was refused with a misleading message.

### Profiling the NAWA compiler
- The report is in [Profiling](PROFILE.md). The main cause of slowness on `all_features`: the check was repeated 29 times.
- No performance fix was applied until a decision was made.

### Faster checking of generics in the NAWA compiler (`3524193`)
- Parts that succeeded are not checked again in every round of copies. `all_features` from 2.5s to 0.95s locally, with the same errors and IR.
- `tools/bench.py` measures the two compilers on Linux and Windows. See [Profiling](PROFILE.md).

### The NIR module experiment (third batch)
- New tests (`tests/reuse/`) for reusing checker results across generic copies (`dbfe5d5`).
- `selfhost/module.nw` writes a program as a NIR file and `nawa run-module` runs it; existing paths unchanged.
- Found an old bug in the NAWA compiler: two identical statements on one line confused their type checks. Not fixed at that point.
- Report in [NIR module](../NIR-MODULE.md).

### Expression identity in the NAWA compiler
- Every expression got a number (`ExprId`) instead of being identified by its text. Fixed 4 cases where a type check was applied to the wrong expression (`tests/identity/`).

### Bootstrapping through the NIR module
- The generations are identical, and the compiler carried in a module writes the same LLVM IR (`tests/bootstrap.rs`).
- Fixed: a function named `script` ran wrongly in a module and disappeared from the stack trace on the VM.
- Fixed in the NAWA compiler: line numbers and names in run-time errors differed from Rust.
- `run-module` no longer reads any source file except from a folder allowed with `--sources`.

### A trial run and distribution
- `nawa --new-front` runs a program with the NAWA front end (built native), and `tools/dist.py` gathers what a machine without Rust or LLVM needs.
- Details and the compatibility table in [NIR module](../NIR-MODULE.md). The REPL then used the Rust front end only.

### Decisions of the batch and the next phase
- A performance budget for the new front end; faster `==` between strings, type hints, the module writer and the GC limit. Numbers in [NIR module](../NIR-MODULE.md), section 12.
- The distribution was tried in a clean Windows container.
- Two drafts for review, without implementation: [REPL design](../REPL-DESIGN.md) and [RFC: NAWA Systems](RFC-SYSTEMS.md).

### A REPL on the NAWA front end
- `nawa --new-front` without a file: a persistent session; earlier input is compiled again and not run again. See [REPL design](../REPL-DESIGN.md).
- The NIR module became version 4.
- Fixed: the Dist check sometimes failed because docker mixed the order of stdout and stderr.

### The NAWA front end becomes the only one
- `nawa` uses the NAWA front end for running, tests, the REPL and `build`, when `nawa-front` is beside it.
- The Rust front end became legacy and stage 0: `--legacy-front`. New features go to the NAWA front end only.

### NAWA Systems (four stages)
- `native record`, `Int8`, `Memory.sizeOf/alignOf/offsetOf`, with C's layout.
- `Pointer of T`, `RawPointer`, `Slice of T` (and `?`), `unsafe`, `Memory.allocate/free/copy/fill`.
- `nawa build --check-memory`: use after free, double free and leaks.
- `external function` to call C, and `nawa build --link`.
- For built programs only, and the NAWA front end only. Details and limits in [Systems](../SYSTEMS.md).

### Systems foundation, first batch
- `nawa` does not fall back to the Rust compiler by itself: if `nawa-front` is missing it says so and stops.
- `nawac` accepts `--link`. `offset` never produces a pointer with address 0.
- The approved roadmap is in [Roadmap](../ROADMAP.md).

### Pointers and Slice as values
- No longer objects: `at`, `offset` and slicing allocate nothing. A loop of 20 million turns: from about 3.3 s to 0.35 s.
- Five specifications: native representation, memory model, arrays, ownership (draft RFC) and back end.

### Arrays 2.1
- `Array with depth N of T` is the same type as `Array of Array of ... T`, N from 1 to 64.

### Review of phase 3
- Closed a leak: a function, method or lambda returning `Any` accepted `return createBuffer();`, so the buffer was never released.
- An owner is identified by its declaration, not its name: inner names (loop, `catch`, `case`, lambda) do not clash with an outer owner.
- In a call with `move`, every parameter whose default is not constant must be written.
- The native tests check the exit code and that stderr is empty.

### Phase 4: borrowing
- A test or REPL input that fails fatally releases the buffers it made, moved ones included.
- `borrow b as v`, `borrow mut b as v`, and `borrow` parameters of type `View of T` or `MutableView of T`.
- A borrow checker in `Owned.nw`: many readers or one writer, no move while borrowed, and a view does not leave its scope.
