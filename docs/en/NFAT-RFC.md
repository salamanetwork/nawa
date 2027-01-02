# RFC D-007: NFAT, NAWA Foreign ABI Types and Interoperability

[English](NFAT-RFC.md) | [العربية](../ar/NFAT-RFC.md)

**Status: Approved, not implemented** (requested and decided 2 January 2027; decisions in section 8).
Nothing here is built yet; implementation starts after the current assignment's validation gate.

## 1. Aim

Describe foreign data exactly and wrap C, C++ and Rust libraries safely. The only boundary is the
C ABI: no C++ ABI and no native Rust ABI is claimed.

## 2. Audit of the compiler today

Checked on Linux with the front end of `df8d87c`; what is marked implemented is in [C ABI](FFI-ABI.md).

| need | today |
| --- | --- |
| fixed-width numbers, `Float32`, `Bool`, characters | implemented |
| `long`, `size_t`, `wchar_t` by target | no NAWA type; `size_t` is written `UnsignedInteger64` |
| `native record`: C order, natural alignment, nested records | implemented |
| inline fixed-size array in a record | refused: `Array is not a native type` |
| native union | none |
| explicit alignment, packing, bit fields | none |
| C enum across `external` | refused: `external function 'f' cannot take Mode` |
| opaque handle type | none; `RawPointer` loses the type |
| pointer to const | none: C's `const` is not expressed |
| record by value, argument or result | refused |
| variadic functions | not supported (FFI-ABI section 7) |
| C++ and Rust | through `extern "C"`; no fixtures before this RFC |
| callbacks | synchronous, same thread (Phase 3) |

## 3. Design

Syntax below is a proposal. Everything that touches memory stays behind `unsafe`.

### 3.1 C scalars that depend on the target
`CChar`, `CSignedChar`, `CShort`, `CInt`, `CLong`, `CUnsignedLong`, `CSize`, `CPointerDifference` and
`CWideChar` in a module `Nawa.C`, each the fixed-width type of the target chosen when building.
Moving between one of them and `Int` is a written, checked conversion, so that a program correct on
Linux cannot silently cut a value on Windows.

### 3.2 Native unions
```
native union Number
    whole as UnsignedInteger32;
    real as Float32;
end
```
The alignment is the largest member alignment; the size is the largest member size rounded up to that
alignment. No discriminator, no managed member, no hidden representation. Reading and writing a member
are both typed and `unsafe`. Unions stay apart from NAWA's tagged `enum`.

### 3.3 Inline arrays and extended layouts
A field `name as Byte[15]` inside a native record or union only: fifteen items in the record itself,
indexed with bounds checks. Items may be native records. `@align(n)` on a record raises its alignment.

### 3.4 Enums and flags
`enum Mode as Int32` (today `as` takes `Int` and `String` only) crosses as its base type. A foreign
enum or flags value keeps its raw number, including values the declaration does not name: it is open.
Turning it into a closed NAWA enum is a checked conversion that fails for an unknown value. `@flags`
allows `|`, `&` and `~` and keeps unknown bits.

### 3.5 Opaque handles and read-only pointers
`native opaque Sqlite3;` gives a type that only exists behind `Pointer of Sqlite3`: it has no size and
cannot be read, written or moved by offset. `ReadPointer of T` and `ReadSlice of T` are C's
`const T *`: a `Pointer of T` becomes one, never the reverse without `unsafe` and a written cast.

### 3.6 Records and unions by value
Both back ends write IR, and LLVM does not apply the C classification to it by itself. Two ways:

- **A. A C shim.** NAWA writes a small C function per such declaration that takes pointers and makes
  the by-value call; Clang classifies. No classification code of ours. Cost: one more call, and a C
  compile step in `nawa build`.
- **B. Classify in the back end.** System V x86-64: eightbytes of class INTEGER, SSE or MEMORY.
  Microsoft x64: 1, 2, 4 or 8 bytes in a register, everything else by reference. Faster, and easy to
  get subtly wrong.

**Decided: A first, B as the long-term destination.**

- The shim is made only for a declaration that passes or returns an aggregate by value. Ordinary
  programs and the scalar and pointer signatures supported today get none.
- The shim is not the permanent design. The target-specific classifier is the NMBA milestone
  `NMBA-ABI`, and the shim then stays as a differential oracle: both must give the same results.
- Imports, exports, aggregate returns and callback signatures are each verified separately.
- A combination the chosen way cannot pass is rejected with a diagnostic, never guessed.
- The language means the same whichever way is used. No NIR change is expected; if one is needed,
  the design comes back for review.

### 3.7 C++ and Rust
C++: `extern "C"` wrappers that catch every exception and report it as a result. Rust: `extern "C"`,
`#[repr(C)]` types, handles from `Box::into_raw`, and no panic across the boundary.

## 4. Safety

- **Ownership.** Memory is freed by the library that made it. NAWA never frees a foreign pointer, and
  a foreign library never frees NAWA memory. A handle is wrapped in a class with an explicit release.
- **Lifetime.** A pointer lent to C lasts for the call. Nothing foreign may keep a pointer into the
  managed heap.
- **Errors.** No exception, panic or `longjmp` crosses NAWA frames.
- **Checked memory.** What `--check-memory` can know of foreign allocations stays as in FFI Phase 1;
  every new type gets checked and unchecked tests.
- The existing ownership model and the synchronous rule for callbacks do not change.

## 5. Later

Packed records, bit fields, variadic calls and generating bindings from headers. Registered only.

## 6. Milestones

| id | content | needs |
| --- | --- | --- |
| NFAT-0 | this audit, the fixtures | done with this RFC |
| NFAT-1 | `Nawa.C` scalars, sized enums and flags | approval |
| NFAT-2 | opaque handles, read-only pointers | approval |
| NFAT-3 | inline arrays, alignment, native unions | NFAT-1 |
| NFAT-4 | by value through C shims, Linux and Windows | NFAT-3 |
| NFAT-5 | C, C++ and Rust wrappers run in CI | NFAT-4 |
| NMBA-ABI | the internal System V and Microsoft x64 classifier, checked against the shim | NFAT-5, NMBA |

## 7. Acceptance fixtures

[`tests/nfat`](../../tests/nfat) holds a C library, a C++ wrapper and a Rust library, independent of
NAWA, with their layouts asserted at compile time for both targets. `sh check.sh <dir>` compiles
them; on 2 January 2027 this passed on Linux. They are **not** compiled on Windows and **not** part of
CI yet, and no NAWA program calls them yet: that is the acceptance work of NFAT-1 to NFAT-5.

## 8. Decisions (architecture review, 2 January 2027)

1. By value: C shims first, the internal classifier later (section 3.6).
2. `Byte[15]` for inline arrays in native layouts; `native opaque` for typed handles.
3. `Nawa.C` types are distinct types resolved by target, with explicit checked conversions.
4. Read-only native pointers, and native unions without discriminator or managed fields, are accepted.
5. Foreign enums and flags keep an open raw representation; closed enums are checked.

The fixtures compiling on Linux is preliminary evidence only. Interoperability is shown by NAWA
programs calling them on Linux and Windows, during implementation.
