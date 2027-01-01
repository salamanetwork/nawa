# RFC: NAWA Systems

> **Archived record.** Translated from the Arabic original on 30 December 2026. It is not current
> documentation; see [the archive index](README.md).

Status at the time: general direction approved and amended by the review notes (section 15); no
implementation before final approval. Later **approved and implemented**; syntax written here was
proposed. The implemented FFI form is `external function` with `nawa build --link`, not
`extern "C" from`. Current rules: [Systems](../SYSTEMS.md).

## 1. Goal and principles
Write systems code in Nawa (manual memory, calling C, later its own runtime) without changing anything
for those who do not need it.
1. Existing code works unchanged. `unsafe`, `native`, `extern` are **contextual** words.
2. Operations that can corrupt memory are written only inside `unsafe`.
3. **The garbage collector is the default.** Manual memory is an explicit choice.
4. **First version: native compilation only**, x86-64 Windows and Linux. VM, REPL and ARM64 later.
5. LLVM back end first; NIR does not assume LLVM.

## 2. Facts that shaped the design
The GC is precise, does not move objects, and takes roots from a shadow stack. Each array slot takes 16
bytes (value and type): **there was no buffer of contiguous bytes**. Sized types (`Short`, `Int32`,
...) were **value constraints**, not memory sizes. The runtime was about 2,600 lines of Rust.

## 3. Types and pointers

| Type | Meaning |
| --- | --- |
| `Pointer of T` | pointer to a native type, never null |
| `Pointer? of T` | the pointer itself may be null |
| `RawPointer`, `RawPointer?` | address without type; needs an explicit conversion to read |
| `Slice of T`, `Slice? of T` | pointer and length, bounds checked |

`?` follows `Pointer` or `Slice` directly. `Pointer of T?` is an error: a value in native memory is
never null. After `!= null` the type is narrowed, as for ordinary data.

```
unsafe
    var block = Memory.allocate of Int32(10);   // Slice of Int32
    defer Memory.free(block);
    block[3] = 7;
    var p = block.pointer().offset(3);          // Pointer of Int32
    var x = p.read();
end
```
No pointer arithmetic with `+` and `-`; `offset` counts elements. **No pointer to GC-managed data** in
the first version. Pointers may be held in variables, parameters, results, class fields and
`native record`; `Any`, lists of pointers, `Map` keys and JSON are postponed. The GC does not follow
them.

## 4. Manual memory
**Separate from GC memory:** own allocation and release; the GC neither scans nor frees it. **Storing a
GC reference in it is a compile error.** `Memory` gains `allocate`, `free`, `copy`, `fill`; manual
allocations count in `Memory.used` and `Memory.limit`.

| Rule | Detail |
| --- | --- |
| Ownership | who allocates frees; passing a slice or pointer does not transfer it; not checked |
| Lifetime | a slice is valid until the allocation is freed; not tracked, so access is `unsafe` |
| Bounds | `block[i]` and `block[a..<b]` are always checked, with the line |
| Release | `free` takes only what `allocate` returned, once; anything else is undefined (checked mode finds it) |
| Nesting | freeing a block of records does not free what they point to |
| Zero length | a slice of length 0 that may be freed but not read |
| Overflow | a negative or too large count is an error **before** allocating |
| Failure | a clear error, never a silent null |
| New memory | zeroed |
| GC arrays | are not slices; copy explicitly |

A development check mode poisons freed memory and finds double frees and leaks. Custom allocators:
postponed.

## 5. Meaning of `unsafe`
`unsafe ... end` or `unsafe function` (callable only inside `unsafe`). **`unsafe` permits operations
the compiler cannot prove safe; it is not a safety guarantee.**
- **Permits:** reading and writing through pointers and slices, pointer conversion, allocate and free,
  calling `extern`.
- **Does not remove:** type, overflow and bounds checks.
- A normal function may contain `unsafe`; its author is responsible.
- An error inside may corrupt the GC heap and appear later in safe code.
- **Undefined behaviour:** use after free; double free or freeing a non-start; reading outside an
  allocation through a pointer; wrong alignment; converting to a wrong type and using it; a wrong
  `extern` signature; a C function writing outside what it was given.
- **Always defined:** reading `null` (prevented by types), slice bounds (error).
- Memory is shared between tasks: one thread so no data race, but a task may free what another holds.

## 6. `native record`, sizes and ABI
```
native record Header
    kind as Byte;
    size as UnsignedInteger32;
end
```
A copied value, not a GC object. Existing types are reused; only `Int8` is added.

| Type | Size and alignment |
| --- | --- |
| `Bool`, `Byte`, `Int8`, `AnsiCharacter` | 1 |
| `Short`, `Word`, `WideCharacter` | 2 |
| `Int32`, `UnsignedInteger32`, `Float32`, `Char` | 4 |
| `Int`, `UnsignedInteger64`, `Float` | 8 |
| `Pointer`, `RawPointer` | 8 |

Fields in written order, each aligned; the record takes the largest alignment and a size multiple of it
(the C layout on x86-64). Forbidden: `String`, `Array`, classes, empty records. Postponed: `packed`,
unions, fixed array fields. `sizeOf`, `alignOf`, `offsetOf` are compile-time. Outside `native` these
types keep their old behaviour.

## 7. FFI
**C ABI only** (System V on Linux, Win64 on Windows).
```
extern "C" from "m"
    function cos(x as Float64) as Float64;
end
```
Allowed: numbers, `Bool`, pointers, `Void`. Strings are copied explicitly into zero-terminated manual
memory that you free. A Nawa error does not cross C. A C call blocks **all tasks**. Postponed: dynamic
loading, callbacks, varargs, atomics, inline assembly, structs by value. Recorded future needs for
replacing the runtime: **exporting** functions with C ABI, and **object files**.

## 8. Intrinsics
First version: `sizeOf`, `alignOf`, `offsetOf`, `addressOf`, `Memory.copy`, `Memory.fill`,
`unreachable`. Later: volatile, atomics, syscall, inline assembly.

## 9. Relation to the rest, and the compile path
Systems is implemented **once**, in `selfhost/` and the runtime, not in the Rust front end. So the
compiler's own code does not use it while Rust builds it first, there is no second front end to compare
with (tests use written output and a C program), and the VM rejects `unsafe`.

At the time, `nawa build` used the **Rust** front end. The path that used the NAWA front end was `nawac`
(`selfhost/nawac.nw`): the NAWA front end, LLVM IR from `selfhost/Llvm.nw`, then clang with the runtime. So
`nawa file.nw` and `nawa build` on a program with `unsafe` gave an error, and a message pointing to `nawac`
was to be added with the implementation. (Today `nawa` uses the NAWA front end.)

| Part | Effect |
| --- | --- |
| GC | does not scan manual memory; data to C is copied; pinning later |
| NIR | pointer and native struct types; alloc, free, load, store, offset, ptrcast, external call |
| LLVM | direct `getelementptr`, `load`, `store`, `declare` |
| runtime | allocation and check mode; stays in Rust |
| VM, REPL | postponed |

**GC threshold from 1 MB to 8 MB** (already done for native programs). Measured on Linux, median of 7:
small program 2.7 ms and 14.0 MB against 2.6 ms and 14.0 MB; 3 million short strings 670 ms and 14.0 MB
against 710 ms and 22.2 MB; with `Memory.limit(4000000)` 65 ms against 54 ms, 14.0 MB, limit respected.
Memory is peak RSS. Small programs are not affected and `Memory.limit` still works, because passing it
forces a collection before 8 MB. A program making many temporary strings took about 8 MB more and was about
6% slower in this measurement; the gain was for programs with more live data, such as the compiler.
Proposed: keep 8 MB and look again if memory-limited programs appear.

## 10. Freestanding and bare metal
**Freestanding (wanted later):** an operating system exists; no full runtime or GC; C library allowed
through `extern`; needed to write the runtime in Nawa. Functions, `native record`, numbers, `Bool`,
`Char`, control flow and pointers work; `String`, arrays, maps, classes, closures, `throw`, tasks,
`Decimal` and the standard library do not. Needs a panic handler and a compile check. **Bare metal** is
not a goal. Neither is in the first version.

## 11. What a runtime in Nawa needs

| Step | Moved from Rust | Needs |
| --- | --- | --- |
| R1 | string and number functions | pointers, `native record` |
| R2 | heap and GC | allocation from the system, GC-free code, global variables |
| R3 | green threads | stack switching (assembly) |
| R4 | no Rust | all of the above and identical `Float`/`Decimal` printing |

## 12. First version and steps
In: `unsafe`, `native record`, `Int8`, `Pointer of T`, `RawPointer`, `Slice of T`, allocate, free, copy,
fill, `extern "C"`, basic intrinsics. Steps, each with tests: records and sizes; `unsafe`, pointers and
slices; memory check mode; `extern` and linking. Postponed: VM, REPL, ARM64, freestanding, export,
object files, callbacks, varargs, atomics, assembly, dynamic loading, pinning, unions, allocators.

## 13. Risks

| Risk | Mitigation | Alternative |
| --- | --- | --- |
| language complexity | everything new is inside `unsafe` and `native` | library functions only, without type checks |
| memory errors | slices, check mode, written undefined behaviour | Rust-like ownership: safer, against the simplicity principle then |
| not testable on the VM | clear rejection | VM simulation later |
| ABI differences | sized types only, tests on both systems | one platform first |
| GC reference lost in manual memory | refused by the type system | pinning later |

## 14. Acceptance tests
All old tests pass and `unsafe`/`native` still work as names; `sizeOf`/`offsetOf` match a C program; a
linked list in manual memory without leaks in check mode; calls into the C library on both systems;
every refusal has a tested message; a program mixing GC and manual memory under `NAWA_GC_STRESS`;
deterministic compiler generations.

## 15. Review notes and where they went
Native only (1, 12); x86-64 only (1, 12); pointer names and nullability (3); `native record` and ABI
(6); GC by default (1); separate memories (4); slices, ownership, lifetime, overflow (4); `unsafe` (5);
C ABI and future needs (7); postponed items (7, 12); freestanding and bare metal (10); GC threshold
(9); compile path (9). All were settled and all four steps implemented.
