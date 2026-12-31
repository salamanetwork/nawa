# FFI Phase 1: implementation and test plan

[English](FFI-PLAN.md) | [العربية](../ar/FFI-PLAN.md)

**Implementation complete (1.0 to 1.3 and the corrective closure, 31 December 2026), pending final independent
closure review.** Design: [FFI RFC](FFI-RFC.md), [C ABI](FFI-ABI.md).

## 1. Phases

Each ends with tests on Linux and Windows and a review.

| Phase | Content |
| --- | --- |
| 1.0 | Fix defects 1, 3, 5, 6; foreign memory is read through explicit foreign access (defect 2) |
| 1.1 | `Nawa.FFI` strings: lengths, `cString`, UTF-16, conversions back, `FfiError` |
| 1.2 | `FFI.slice of T(pointer, length)` |
| 1.3 | Aligned `OwnedBuffer` storage (defect 4), then `view.pointer()` for `external` arguments |

## 2. Components that would change

| Component | Change |
| --- | --- |
| `lib/Nawa/FFI.nw` | new: the public functions and `FfiError` |
| `selfhost/Pointers.nw` | `FFI.slice`; natives for byte copies |
| `selfhost/Owned.nw` | allow `view.pointer()` in an `external` argument only |
| `selfhost/Llvm.nw` | `signext` for `char`; `Char` check; the new natives |
| `selfhost/Loader.nw`, `src/loader.rs` | the library file list |
| `selfhost/Report.nw`, `Checker.nw` | defects 5 and 6 |
| `runtime/native.rs` | ranges NAWA knows, foreign slices |
| `runtime/lib.rs` | UTF-8 and UTF-16 conversion and validation |
| `src/owned.rs` | aligned storage |
| VM, NIR format, parser | no change |

## 3. Test matrix

Each row runs native with a small C fixture, also with `--check-memory` and `NAWA_GC_STRESS`.

| Case | Expected |
| --- | --- |
| empty, ASCII, Arabic, emoji, combining marks: to C and back | equal text, byte count seen by C equals `utf8Length` |
| U+0000 inside, `cString` | `FfiError`; `utf8` passes all bytes |
| invalid UTF-8, lone surrogate, no terminator within the limit | `FfiError` |
| `Pointer?` null and `""` | stay different |
| 100 MB string; `Memory.limit` passed | converts; clear error, no leak |
| C writes into a mutable buffer; reports too large a length | visible; slicing error |
| foreign allocation: read, library free; `Memory.free` of it | works; error |
| foreign memory under `--check-memory` | no false report |
| NAWA use after free and overrun under `--check-memory` | still reported |
| `FFI.slice` negative length, overflow, misalignment | error |
| `OwnedBuffer` pointer stored in a variable, returned, on the VM | refused |
| move or second mutable borrow while lent | refused |
| throw between allocate and free | `defer` frees |
| `char` 0x80 to 0xFF; invalid `Char` from C | correct value; error |
| Windows `long`-sized wrapper functions | correct |
| `external` on the VM and REPL | the existing message |

## 4. Benchmarks

Median of 9 runs with the range, before and after: converting 100 bytes and 1 MB each way; a loop of
`FFI.slice` indexing against `p.offset(i).read()`; a checked build (time and memory);
size of a program that uses no FFI (must not grow measurably).

## 5. Deferred

Export, object files, static and shared libraries, callbacks, variadics, structs by value, C++ ABI,
loading at run time, freestanding, own linker or back end, NIR version 6, reborrowing.

## 6. Decisions of the review

| # | Decision |
| --- | --- |
| 1 | Fix the audited defects: approved |
| 2 | C strings as slices, no `CString` type: approved |
| 3 | `FfiError` for refused conversions: approved |
| 4 | `FFI.slice of T`: approved, with an explicit foreign type and no free right |
| 5 | Lending: `MutableView` only, as a direct `external` argument |
| 6 | Accepting unknown addresses in checked mode: **rejected** |
| 7 | NIR version 5 kept; no target-dependent C types; no symbol renaming |

## 7. Measured (31 December 2026)

Linux x86-64, 2 CPUs (Intel Xeon 2.10 GHz), clang 18.1.3. Median of 9 runs (3 for whole checked programs),
lowest and highest in brackets. Repeat with `python3 bench/systems/run.py`.

| Case | Ordinary | `--check-memory` |
| --- | --- | --- |
| 200,000 × 100 bytes to C (`cString` and free) | 23 ms (23-28) | 204 ms (200-211) |
| 200,000 × 100 bytes from C | 42 ms (40-48) | 43 ms (41-97) |
| 200 × 1 MB to C | 25 ms (25-26) | 41 ms (38-46) |
| 200 × 1 MB from C | 94 ms (93-95) | 95 ms (92-96) |
| 200 million reads by `ForeignSlice` index | 0.78 s (0.75-0.88) | 15.0 s (15.0-15.0) |
| the same by `p.offset(i).read()` | 1.43 s (1.27-4.38) | refused |
| 100 million calls of a C function | 0.158 s | 0.159 s |
| 10 million calls given `view.pointer()` | 0.083 s (0.079-0.089) | 0.228 s |
| the same calls with manual memory | 0.045 s (0.042-0.046) | 0.046 s |

Against the compiler before this work (`f1b6a55`), programs without FFI: `fib`, `loop`, `primes` and `float`
run in the same time, and their files are about 41 KB larger (0.7%), more than the plan wanted. A loop that
makes and reads `OwnedBuffer` items went from 0.36 s to 0.20 s with the word storage.

**Where the size comes from** (measured after the closure on a program that prints one line: 5,792,816 to
5,838,984 bytes). The added code is in the runtime: the range maps behind foreign-slice checks, new code for
owned storage, and the `Nawa.FFI` text functions. It is in every program because NAWA does not ask the
linker to drop unused sections: with `-Wl,--gc-sections` given to Clang by hand, the old and the new program
are 4,591,168 and 4,588,520 bytes. That option is not turned on here; it changes every program and needs its
own tests.

**Programs without FFI** never call the function that turns range tracking on (no such call in their IR).
Allocations, counted with a `malloc` shim on 10,000 rounds of one 13-byte owned buffer and one 13-byte
`Memory.allocate`:

| Build | Allocations | Bytes asked for |
| --- | --- | --- |
| before FFI (`f1b6a55`), ordinary | 40,037 | 1,245,844 |
| now, ordinary | 40,037 | 1,275,844 (whole words: 3 per buffer) |
| now, one foreign slice made each round | 40,040 | 1,276,327 |
| before FFI, `--check-memory` | 241,432 | 8,004,260 |
| now, `--check-memory` | 241,432 | 8,034,260 |
| now, `--check-memory` with the foreign slice | 242,891 | 9,628,519 |

These are requests, not resident memory, and only one buffer was alive at a time.

**Later, performance:** make checked `ForeignSlice` indexing cheaper (no unsafe global cache, no skipped
check), and drop unused sections when linking.

Limits: one shared machine; times are of whole processes except the text rows, which are timed inside with a
1 ms clock; peak memory stayed at the floor the method can see (about 16 MB) except checked text (45 MB);
Windows was not measured. The times were taken before the closure.
