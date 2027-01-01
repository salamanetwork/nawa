# Experiment: a NIR module from the Nawa compiler to the VM

> **Archived record.** Translated from the Arabic original on 30 December 2026. It is not current
> documentation; see [the archive index](README.md).

A record of a proof of concept and its measurements. The current specification is
[NIR module](../NIR-MODULE.md). At the time it did not change `run`, `build`, `nawac` or bootstrapping.

## 1. What was built
```
file.nw ──► Nawa front end (loader → checker → NIR) ──► file.nwm ──► Rust: read → verify → bytecode → VM
            selfhost/module.nw                                       nawa run-module
```
`selfhost/ModuleWriter.nw` writes, `src/module.rs` reads, checks and makes bytecode, `nawa run-module`
runs (`NAWA_TIMINGS=1` shows load time), `tests/module.rs` requires the same output, error and exit code.

```
nawa selfhost/module.nw lib/Nawa examples/module_poc/poc.nw poc.nwm
nawa run-module poc.nwm
```

To undo the experiment: delete these files, the two lines `mod module` and `run-module` in `src/main.rs`,
and the module measurement in `tools/bench.py`.

## 2. File shape (version 5)
Text, one item per line, tab-separated: `nawa-module`, `file`, `function` (name, parameters, result),
`shown`, `regs`, `local`, `block`, instruction lines `i`, `end`, `end-module`. Version 5 added
`newpacked` (arrays of sized items); version 4 added the REPL's `mark` lines; older readers refuse
newer files. A wrong version is refused. The file is untrusted input: every number is checked and it
passes `verify::module`. Calls are by name. Only reachable functions are written. The start is
`@script`, which no program can write (before version 3 it was `script`, and a user function of that
name was called by mistake).

## 3. First results
Same output, and errors point to the right line with the call chain. Of 82 programs: 44 identical, 0
different, 38 refused with `not yet` (mostly classes). 4,000 randomly damaged files, twice: no panic.
The one difference found (`main` arguments) was fixed.

## 4. Measurements (Linux, 2 cores, median seconds)

| | demo (40 lines) | 300 functions (2,700 lines) |
|---|---|---|
| `nawa file.nw` | 0.004 | 0.020 |
| front end on the VM | 0.297 | 2.109 |
| front end native | 0.024 | 0.578 |
| `run-module` | 0.002 | 0.024 |
| total (VM / native) | 0.299 / 0.026 | 2.133 / 0.602 |

On CI (4 cores, `8068efc`): total native 0.019 and 0.232 s on Linux, 0.045 and 0.400 s on Windows.
**Conclusion:** the file is cheap for Rust; the cost is the front end, 4 to 30 times slower than the
Rust path.

## 5. Data the module needed later

| Feature | To be added to the module |
| --- | --- |
| Classes, records | fields and types, vtable, parent, record flag, interfaces, table of function names (for interface calls), shapes for printing, class sets for `is` and `catch`, `obj` and `iface` types |
| Library classes | `Error`, `Set` and the others are written like any class |
| Generics | probably nothing: copies are made before NIR; unique names are enough (templates only for separate compilation) |
| Contracts | `require`, `ensure`, `assert` already moved and tested; `invariant` needs a check function per class |
| Statics | list of name and type, `loadstatic`/`storestatic`, and where each is initialised in the script |
| Tests | test names and a start function each; the writer drops what the script cannot reach, so they are roots |
| Exceptions | `Invoke`, `Throw`, `Rethrow`, `Caught`, `HoldTrace`, based on class `Error` |
| Function values, tuples | reading `fn` and `tuple` types (the instructions exist) |
| Safety | `verify` did not check native signatures (an error appeared at run time, without panic); a signature table was needed before official use |

## 6. Expression identity (done)

Nawa told expressions apart by their **text** inside the statement, which confused two identical ones
(`tests/identity/`): two arms of one `match` (`short(v + 1)` and `long(v + 1)`), two identical statements on a
line, a macro putting its argument in two places, two copies of an untyped function. A statement number alone
is not enough, so `ExprId` was built: `Expr` became `record(id, kind)` and lambda parameters have an id too;
the walker keeps ids when rebuilding the tree; each generic copy takes new ids and a repeated expression gets
a new one before the first check. The line stays on the statement, so messages did not change, and checking
again does not renumber units that were not rewritten. `StmtId` was not added: nothing needed it. On 335
programs the IR and messages were the same except the four cases that had been wrong. The Rust compiler did
not change (it uses node addresses).

## 7. Hardening: read, check, run
`read` gives `Unchecked` (shape and size limits), `check` gives `Checked` (types, registers, calls,
native signatures), `bytecode` is what runs: no step can be skipped. Limits: 64 MB file, 50,000
functions, 100,000 registers and 50,000 blocks per function, 2 million instructions, and a bound on
blocks times registers. **By default no source file is read** for error messages; `--sources <folder>`
allows it, only regular `.nw` files up to 16 MB inside that folder, textually and after following
links; names with control characters are refused.

**Important:** an accepted module is well formed but **not safe to run from an untrusted source**: it
can do all a Nawa program can, loop for ever or use up memory. There is no sandbox, and the damaged-file
test is encouraging, not a guarantee.

## 8. Coverage, group by group

Each group has a program in `tests/modules/` that must be **accepted** and match `nawa` in output, error
messages and exit code.

| Group | State |
| --- | --- |
| tuples and function values (with lambdas that change variables, runtime errors with stack trace) | done |
| classes, records, interfaces (with invariants and tasks) | done (file version 2) |
| exceptions (`throw`, `try`/`catch`, `defer`, uncaught error with trace) | done |
| statics and their first values | done |
| `test` blocks | done |

Tuple and function types are limited to 256 parts so that copying them while verifying stays cheap.

### File version 2

All names are declared before any type that uses them.

| Line | Meaning |
| --- | --- |
| `iface name` | interface |
| `class name parent\|- record` | class |
| `in name`, then `field`, `method`, `meets`, `invariant` | contents of the class |
| `function ... method\|-` | whether the function works on an object (for invariants) |

The writer includes only classes the program reaches. The reader checks that a child has all that its parent
has with the same types and that parents do not form a loop. **Not checked:** argument types of interface
calls, and that `unwrap` follows an `is` check; so the VM returns an error, instead of crashing, when a field
or method is missing. At this version 74 programs were identical, 9 refused (`try` or statics), 0 different;
later all 87 tried were identical, and `tests/module.rs` fails if any returns to `not yet`.

To test `test` blocks:

```
nawa selfhost/module.nw lib/Nawa file.nw out.nwm test
nawa run-module --test out.nwm
```

A generic method in a class has no shared code in the Nawa compiler (only its copies), so `method -` is
written and nothing can call it.

## 9. Bootstrapping through the module
`tests/bootstrap.rs` (release, Linux and Windows, no clang): the Nawa front end writes itself as a
module and each generation writes the next; three generations are byte-identical. The compiler as a
module writes the same LLVM IR for itself as from source. Five manual paths gave the same SHA-256.
Identity depends on the same library paths.

## 10. LLVM IR differences between the two compilers
Found by comparison and fixed: line of the `for` counter overflow, constructor errors with line 0, line
of the `catch` type test, instance names in stack traces. Remaining, without effect on output: numbering
order, `alloca` order, per-type copies of `Array.join`/`copy`, an extra block in `script`, float
spelling; and 3 places in the compiler where an inner line of a multi-line call differs (only visible on
stack overflow).

## 11. Trial and distribution

```
nawa --new-front program.nw [arguments]
nawa --new-front test program.nw
```

The front end written in Nawa was built natively as `nawa-front` beside `nawa`, with the library in
`lib/Nawa` (`NAWA_FRONT`, `NAWA_LIBRARY`). `nawa` ran it to write a module in a private temporary folder, read
and deleted it, checked it and ran it on the VM. The default was not changed then: `nawa program.nw` used the
Rust front end. `tools/dist.py <folder>` puts `nawa`, `nawa-front` and `lib` together and needs cargo and
clang only when packaging; the `Dist` workflow builds on Linux (Ubuntu 22.04, needs glibc) and Windows and
tries the result in a clean environment.

Compatibility (502 comparisons on the project's files and error programs; `tests/front.rs` repeats the most
important):

| Command | State |
| --- | --- |
| running a file, with arguments, stdin and exit code | identical |
| `test` | identical |
| compile errors and runtime errors | identical |
| "main file does not exist" | identical |
| "module does not exist" | same message **without** the operating system's reason at the end |
| `repl` | supported, same output as the Rust one in `tests/repl/` ([design](../REPL-DESIGN.md)) |
| `build`, `ir` | unchanged, Rust front end |

## 12. Measurements after full coverage (CI, commit `1ed1a67`, median seconds)

| Program | Linux: Rust / new / native | Windows: Rust / new / native |
| --- | --- | --- |
| hello | 0.002 / 0.015 / 0.001 | 0.007 / 0.035 / 0.006 |
| netaudit | 0.008 / 0.064 / 0.001 | 0.014 / 0.103 / 0.007 |
| fib | 0.877 / 0.888 / 0.021 | 1.066 / 1.096 / 0.025 |
| loop | 17.8 / 17.7 / 0.37 | 18.4 / 18.4 / 0.38 |
| primes | 54.0 / 54.1 / 0.53 | 70.7 / 70.7 / 0.54 |

Compiling the whole compiler to IR: Rust 0.32 / 0.43 s, Nawa native 5.1 / 6.7 s; peak memory 64 to 68
MB against 206 to 220 MB. Start-up of the new front end was 5 to 8 times slower for small programs,
under 0.11 s here. Running itself did not change (the same VM). A very large program (the compiler, about
3.6 MB of NIR) took seconds against under half a second. Native ran 40 to 190 times faster than the VM, the
reason for the native back end and unrelated to the front end. Found while measuring: the module writer
scanned all classes for every register (12 s became 1 s). On Windows the memory measured for `--new-front` is
that of `nawa` only.

**Budget and improvement** (`dc100d8`): accepted indicators (not CI failures): `hello` 50 ms,
`netaudit` 150 ms, compiler to module 5 s, compile memory 256 MB; measured 34/9 ms, 92/40 ms,
3.0/1.7 s, 130/128 MB (module) and 215/211 MB (IR) on Windows/Linux. Changes: string `==` no longer
allocates; the type hint is computed only on error; class lookup by name; native GC does not collect
below 8 MB. Output byte-identical.

The clean Windows distribution was tried in a `servercore:ltsc2025` container without Rust, LLVM or the
Visual C++ runtime, **not** on a user's Windows 10/11.

## 13. Recommendation then
Alternative A is technically possible and matched in what it covered, and bootstrapping through it
worked. Deciding on a single front end was to be a separate proposal; until then Rust stayed the
reference.
