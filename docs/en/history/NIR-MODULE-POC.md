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

## 5 and 6. Data then needed, and expression identity
To cover the language the module needed classes and records, library classes, `invariant`, statics,
tests, exceptions, function values, tuples and native signature checking. Nawa told expressions apart by
their **text**, which confused two identical ones (`tests/identity/`): `Expr` became `record(id, kind)`;
the walker keeps ids, generic instances take new ones. On 335 programs the IR and messages were the same
except four cases that had been wrong.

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
Tuples and function values; classes, records and interfaces (file version 2); exceptions; statics; test
blocks: all done. All 87 programs tried were then identical. Not verified by the reader: argument types
of interface calls, and that `unwrap` follows an `is` check; the VM returns an error instead of crashing.
To test `test` blocks: `nawa selfhost/module.nw lib/Nawa file.nw out.nwm test`, then
`nawa run-module --test out.nwm`.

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
`nawa --new-front program.nw` used the native `nawa-front` next to `nawa` (`NAWA_FRONT`,
`NAWA_LIBRARY`). The default was not changed then. `tools/dist.py` needs cargo and clang only when
packaging; the `Dist` workflow tries the result in a clean environment. 502 comparisons: run, `test`,
errors and REPL matched; "module not found" lacked the operating system's reason; `build` and `ir` still
used Rust.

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
under 0.11 s. Native ran 40 to 190 times faster than the VM.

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
