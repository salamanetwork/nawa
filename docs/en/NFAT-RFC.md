# RFC D-007: NFAT, NAWA Foreign ABI Types and Interoperability

[English](NFAT-RFC.md) | [العربية](../ar/NFAT-RFC.md)

**Status: Proposed** (2 January 2027). Requested by the project owner. Nothing here is implemented or
approved; implementation starts after the current validation gate and an architectural approval.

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
Size and alignment are the largest member's. No discriminator, no managed member, no hidden
representation; reading a member is `unsafe`. Unions stay apart from NAWA's tagged `enum`.

### 3.3 Inline arrays and extended layouts
A field `name as Byte[15]` inside a native record or union only: fifteen items in the record itself,
indexed with bounds checks. Items may be native records. `@align(n)` on a record raises its alignment.

### 3.4 Enums and flags
`enum Mode as Int32` (today `as` takes `Int` and `String` only) crosses as its base type. A value that
comes from C and names no member is an error at a checked conversion, never a silent enum value.
`@flags` allows `|`, `&` and `~` and accepts any combination of the declared bits.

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

Recommendation: **A first**, B later as part of the back-end work (NMBA), tested against A.
No NIR change is expected; if one is needed, the design comes back for review.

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
| NFAT-4 | by value through C shims, Linux and Windows | NFAT-3, decision A or B |
| NFAT-5 | C, C++ and Rust wrappers run in CI | NFAT-4 |

## 7. Acceptance fixtures

[`tests/nfat`](../../tests/nfat) holds a C library, a C++ wrapper and a Rust library, independent of
NAWA, with their layouts asserted at compile time for both targets. `sh check.sh <dir>` compiles
them; on 2 January 2027 this passed on Linux. They are **not** compiled on Windows and **not** part of
CI yet, and no NAWA program calls them yet: that is the acceptance work of NFAT-1 to NFAT-5.

## 8. Open questions

1. By value: A or B?
2. The spelling `Byte[15]` for inline arrays, and `native opaque`.
3. Are `Nawa.C` types distinct types (recommended) or aliases of the fixed-width ones?
