# FFI Phase 1: implementation and test plan

[English](FFI-PLAN.md) | [العربية](../ar/FFI-PLAN.md)

**Proposed, not approved.** Design: [FFI RFC](FFI-RFC.md), [C ABI](FFI-ABI.md).

## 1. Phases

Each ends with tests on Linux and Windows and a review.

| Phase | Content |
| --- | --- |
| 1.0 | Fix defects 1, 3, 5, 6; checked mode accepts foreign memory (defect 2) |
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
| `runtime/native.rs` | guard bytes, foreign addresses, foreign slices |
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
`FFI.slice` indexing against `p.offset(i).read()`; a checked build with guard bytes (time and memory);
size of a program that uses no FFI (must not grow measurably).

## 5. Deferred

Export, object files, static and shared libraries, callbacks, variadics, structs by value, C++ ABI,
loading at run time, freestanding, own linker or back end, NIR version 6, reborrowing.

## 6. Decisions for the owner

| # | Decision | Recommendation |
| --- | --- | --- |
| 1 | Fix the seven audit items before new features (item 7 stays documented) | yes, as Phase 1.0 |
| 2 | C strings as slices, no `CString` type | yes |
| 3 | `FfiError` rather than `null` for refused conversions | yes |
| 4 | Add `FFI.slice of T` | yes |
| 5 | `view.pointer()` only as an `external` argument | yes |
| 6 | Checked mode: unknown addresses pass, guard bytes instead | yes, losing wild-pointer reports |
| 7 | No target-dependent C types yet | yes |
| 8 | Symbol renaming syntax | later |
