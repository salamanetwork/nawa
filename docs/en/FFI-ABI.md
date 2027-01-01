# NAWA C ABI (initial specification)

[English](FFI-ABI.md) | [العربية](../ar/FFI-ABI.md)

**Implemented** describes the compiler today. **Proposed** is not built and not approved. C is the only
baseline. C++ is reached through `extern "C"` wrappers; no C++ ABI is supported.

## 1. Targets

| Target | ABI | State |
| --- | --- | --- |
| x86-64 Linux | System V | Implemented, tested in CI |
| x86-64 Windows (MSVC) | Microsoft x64 | Implemented, tested in CI |
| anything else | | not supported; no cross compiling |

The calling convention is the platform's C convention, applied by clang to the IR that NAWA writes. The
IR names no target: clang builds for the machine it runs on.

## 2. Types (implemented)

| NAWA | C | Size = alignment | LLVM | Extension |
| --- | --- | --- | --- | --- |
| `Int8` | `int8_t` | 1 | `i8` | sign |
| `Byte` | `uint8_t` | 1 | `i8` | zero |
| `Short` | `int16_t` | 2 | `i16` | sign |
| `Word` | `uint16_t` | 2 | `i16` | zero |
| `Int32` | `int32_t`, C `int` | 4 | `i32` | |
| `UnsignedInteger32` | `uint32_t` | 4 | `i32` | |
| `Int` | `int64_t` | 8 | `i64` | |
| `UnsignedInteger64` | `uint64_t`, `size_t` | 8 | `i64` | |
| `Bool` | `bool` | 1 | `i1` | zero |
| `AnsiCharacter` | `char` | 1 | `i8` | sign |
| `WideCharacter` | `char16_t`, Windows `wchar_t` | 2 | `i16` | zero |
| `Char` | `char32_t`, Linux `wchar_t` | 4 | `i32` | |
| `Float32` | `float` | 4 | `float` | IEEE 754 |
| `Float` | `double` | 8 | `double` | IEEE 754 |
| `Pointer`, `RawPointer` | pointer | 8 | `ptr` | |
| no result | `void` | | `void` | |

- **C `long`** is 8 bytes on Linux and 4 on Windows, and has no NAWA type: use a C wrapper with fixed
  widths. The same holds for any other platform-dependent type.
- `Bool` in native memory must hold 0 or 1.
- `Char` must be a Unicode scalar value. One from C or native memory is checked, and a wrong one is fatal.

Narrow values are widened by the caller on Linux (System V). The Windows x64 convention does not ask for it,
and clang marks few of them there; NAWA writes the same marks on both, which is harmless.

## 3. Records, pointers, null

- A `native record` has C field order, natural alignment and tail padding; no packing, no explicit
  alignment, no unions, no bit fields, no fixed arrays.
- It crosses the boundary only by pointer. By value: not supported.
- `Pointer of T` is never null; `Pointer? of T` may be. A NULL returned into a non-null type stops the
  program with an error. A non-null **parameter** is guaranteed by NAWA's types; C's `const` is not
  expressed.
- `Slice` and `String` are not C types.

## 4. Symbols and linkage

- The symbol is the NAWA function name, unchanged. `main` and names beginning with `nawa` are reserved.
- A symbol that is not a valid NAWA name cannot be bound. One declaration per program.
- Libraries are given at build time with `--link`, static or shared as the system linker does. No
  loading at run time.
- **Open:** binding a symbol under another name would need an attribute: new syntax, not proposed here.

## 5. Errors at the boundary

- C reports errors by its results; NAWA does not read `errno` or `GetLastError` (use a wrapper).
- A C++ exception or `longjmp` passing through NAWA frames is undefined behaviour: the GC's roots and
  `defer` would be skipped. A wrapper must catch everything.
- A NAWA error never enters C: a [callback](FFI-CALLBACKS-RFC.md) cannot say `throws`, and an [export](#9-exports-phase-2) cannot say `throws`.
  A fatal error in an exported function ends the host process.
- `Env.exit`, fatal errors and C's `exit` end the process without running the others' cleanup.
- C's `stdout` buffer and NAWA's output are separate; their order may differ.

## 6. VM and native

The VM, the REPL and the legacy front end refuse `external`, native types and `unsafe` memory. There is
no plan to emulate C calls on the VM. `OwnedBuffer` works on both, but lending it to C is native only.

## 7. Variadic functions

Not supported. Declaring one with fixed parameters is accepted today and may work for some argument
types; it is not correct on every ABI and must not be relied on.

## 8. Added in Phase 1

`AnsiCharacter` is passed as C `char` is on the two targets (signed on both; do not assume it of other
platforms: declare `signed char` or `unsigned char`, that is `Int8` or `Byte`, when it matters).
"As C `char`" holds for the tested builds: Clang with its default options for x86-64 Linux and for x86-64
Windows (MSVC). An option such as `-funsigned-char` or `/J` changes C, not NAWA.
`Char` and `WideCharacter` from C are validated: a `WideCharacter` is one character, so a surrogate from C
is fatal. It does not hold UTF-16 code units; declare those as `Word`.
The layout and value tests compare with C on both systems. The test of the extension attributes against
Clang's asks for less on Windows, where Clang writes few of them.
`ForeignSlice` through `FFI.slice`; `view.pointer()` of a
`MutableView` as an `external` argument.

## 9. Exports (Phase 2)

[Libraries for C](EXPORTS-RFC.md) use the types and conventions above in the other direction. A narrow
argument from C is widened inside the wrapper whatever its upper bits hold; a narrow result is extended as
the platform's C convention asks. `WideCharacter` and `Char` arguments are validated. NULL for a non-null
pointer is fatal. The symbol is the function's name or the text of `@export("...")`.
