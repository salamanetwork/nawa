# FFI Phase 1: C strings, buffers and ownership (RFC)

[English](FFI-RFC.md) | [العربية](../ar/FFI-RFC.md)

**Status: conditionally approved, Phases 1.0 to 1.3 implemented (31 December 2026), awaiting review.** The audit
table describes the compiler at commit `814f71b`, before this work. What works now is described in
[Systems](SYSTEMS.md). Companions:
[C ABI](FFI-ABI.md) and [implementation and test plan](FFI-PLAN.md).

## 1. Audit of what exists

Checked against the source and with small programs on Linux x86-64.

| Area | State | Notes |
| --- | --- | --- |
| `external function`, calls only in `unsafe` | Implemented | NAWA front end, built programs only; the VM refuses with a message |
| Symbols | Implemented, limited | the NAWA name is the C symbol; one declaration per program; no renaming |
| `--link` (`nawa build`, `nawac`) | Implemented | a file as it is, a name as `-l<name>`; a missing symbol is clang's error |
| Numbers, `Bool`, `Char` types | Implemented | see the [ABI](FFI-ABI.md); no C `long` |
| `Pointer`, `Pointer?`, `RawPointer`, `Slice` | Implemented | a slice does not cross into C |
| `native record` | Implemented | by pointer only; layout compared with C on Linux and Windows |
| `String` | Managed only | UTF-8 inside the runtime, no terminator, address never given out; no byte view, no conversion |
| `OwnedBuffer`, `View`, `MutableView` | Implemented | no pointer of any kind can be taken: C cannot receive one |
| GC and manual memory | Implemented | the GC never looks into manual memory; no pinning |
| A slice over memory from C (pointer and length) | **Missing** | only unchecked `p.offset(i).read()` |
| Tests | Partial | `tests/native/ffi.nw` and `ffi.c`: scalars, record pointers, nullable pointer |

### Defects found by the audit (not changed in this design step)

1. **`AnsiCharacter` arguments are not sign-extended.** C `char` is signed on x86-64, but the call
   says `i8 zeroext` where `signext` is needed. A C function `int widen(char c)` receives 233, not -23, for the byte
   0xE9 (seen on Linux; Windows not tried).
2. **`--check-memory` rejects every read of memory that C owns**: "1 bytes at this address are not
   inside allocated memory". A correct program that reads a returned C string fails under checking.
3. **A `Char` from C or native memory is not validated**: 0x110000 becomes a `Char` that safe code
   then holds. A lone surrogate from `WideCharacter` silently becomes U+FFFD.
4. **`OwnedBuffer` storage is a byte vector**, so only alignment 1 is promised. It must be fixed before
   its address is ever given to C.
5. A second declaration of an `external` is reported as "line 4100000004": an internal place leaks.
6. An `external` returning `Int32` without `import Nawa.Types.*` says it "cannot give Int32 back"
   instead of naming the missing import.
7. A declaration that does not match the C function is accepted (`malloc` as `(Int32) as Int32`
   builds and prints rubbish). This is inherent to C and stays undefined behaviour.

## 2. Principles

- No new keyword or syntax. New operations are library functions in `Nawa.FFI`; the compiler and
  runtime add only what a library cannot write.
- Every allocation and copy is a visible call. No `String` or `Slice` parameter converts by itself.
- Nothing is truncated or replaced silently.
- NAWA never frees what it did not allocate.
- `external` and `unsafe` remain the trust boundary.

## 3. C strings

### Representation

A C string is a `Slice of Byte` (or, for UTF-16, `Slice of Word`) whose last element is 0, in manual
memory. No new type in Phase 1: the slice already has bounds, `Memory.free` and `--check-memory`.

```nawa fragment
import Nawa.FFI;

var name = FFI.cString("مرحبا");        // allocates, UTF-8, ends with 0
defer Memory.free(name);
unsafe
    c_greet(name.pointer());
end
```

| Proposed operation | Result | Refuses |
| --- | --- | --- |
| `FFI.utf8Length(s)` | bytes of `s` in UTF-8 | |
| `FFI.utf8(s)` | `Slice of Byte`, no terminator | |
| `FFI.cString(s)` | `Slice of Byte` with terminator | a NUL inside `s` |
| `FFI.utf16CString(s)` | `Slice of Word` (code units) with terminator | a NUL inside `s` |
| `FFI.textFromUtf8(slice)` | `String`, the whole slice | invalid UTF-8 |
| `FFI.textFromCString(p, limit)` | `String` up to the first 0 | no 0 within `limit` bytes; invalid UTF-8 |
| `FFI.textFromUtf16CString(p, limit)` | `String` | no 0 within `limit`; a lone surrogate |

Failures are `FfiError`, a catchable error. `limit` is required: there is no unbounded scan.

### Rules

- **Lengths.** `String.length` counts characters, `utf8Length` counts bytes, the slice of `cString` is
  one longer than that. None is assumed equal to another.
- **NUL.** A `String` may hold U+0000. Converting it to a C string is an error; `utf8` with an explicit
  length passes it.
- **Empty and NULL.** `""` is a valid pointer to one 0. NULL is `Pointer?` holding `null`. They are
  never converted into each other.
- **Mutability.** NAWA has no `const` pointer. The conversion is a copy, so C writing into it cannot
  change a `String`. Writing past the slice is undefined. For a `char *` that C fills, allocate the
  capacity, pass pointer and capacity, and convert the length C reports.
- **Borrowing.** A `String` is never lent to C: it has no terminator, and its address is not part of
  the runtime's promises. Conversions always copy, so the GC needs no pinning or extra rooting.
- **Temporaries.** There are none that the compiler makes. The slice lives until `Memory.free`.
- **Retained pointers.** If C keeps the pointer, the program must not free the slice until the library
  says it forgot it. The compiler cannot check this.
- **Returned strings.** `textFromCString` copies and does not free. Who frees the C string is written
  in the library's documentation; declare its free function as `external` and use `defer`.
- **Encodings.** UTF-8 and UTF-16 (the Windows `W` functions) only. Windows "ANSI" code pages are not
  converted; `AnsiCharacter` stays a raw byte.

### Alternatives considered

| Alternative | Why not in Phase 1 |
| --- | --- |
| `String` accepted by `external` with a hidden temporary | hidden allocation; unclear lifetime if C keeps it |
| A `CString` class | a second kind of owner without tracking; adds little over a slice |
| `owned CString` tracked by the ownership pass | changes the accepted checker; reconsider after Phase 1 |
| `FFI.withCString(s, action)` | convenient, but can be written later as a library function over this |

## 4. Buffers and ownership

### Four kinds of memory

| Kind | Made by | Freed by | Compiler protection |
| --- | --- | --- | --- |
| NAWA manual | `Memory.allocate`, `FFI.cString` | `Memory.free` | bounds only |
| NAWA tracked | `owned Buffer` | the owner, automatically | ownership and borrow rules |
| Foreign | C | the library's own free function | none |
| Lent to C | one of the first two, for a call | still NAWA | none for what C does |

Ownership never moves across the boundary by itself. **NAWA to C:** C copies what it wants to keep;
giving C a block to free is not supported, because C has no access to NAWA's allocator. **C to NAWA:**
either keep the pointer and call the library's free function in a `defer`, or copy into NAWA memory and
free the original at once. `move` of an `OwnedBuffer` into an `external` stays refused.

### Foreign memory: an explicit type

`FFI.slice of T(pointer, length)` (unsafe) gives a **`ForeignSlice of T`**, a type of its own with the
same two words as a slice. Ordinary pointers and slices keep the strict checks of `--check-memory`;
there is no rule that lets an unknown address through.

| Operation | Behaviour |
| --- | --- |
| construction | negative length, size or address overflow, misalignment: error. A range that touches memory NAWA knows (a live block, a freed block still held, an owned buffer): error |
| `f[i]`, `f[i] = v`, `f.fill(v)` | bounds checked; under `--check-memory` the range must still not touch NAWA memory |
| `f[a..<b]`, `f.slice(a, b)` | bounds checked, stays foreign |
| `f.copyTo(slice)`, `f.copyFrom(slice)` | the NAWA side is checked strictly, the foreign side as above |
| `f.pointer()`, `f.at(i)` | a `Pointer of T` for passing back to C; reading through it is checked strictly |
| release | there is none: `Memory.free(f)` does not compile; freeing `f.pointer()` is an error at run time |
| length 0 | allowed for any non-null aligned address; nothing can be read |

The declared length is the programmer's assertion. NAWA cannot know the real size or lifetime of
memory C owns, and `--check-memory` does not make foreign code safe. Memory C gives back that lies
inside NAWA memory (as `strchr` does) is used through the NAWA slice that already covers it.

### OwnedBuffer lent to C

`view.pointer()` exists on a **`MutableView` only** (NAWA has no `const` to protect a `View`), written
directly as an argument of an `external` call. It cannot be stored, returned, captured, sent to a
task, converted or passed to a NAWA function. An external function that gives back a pointer cannot
be lent to, since it could hand the lent address on. The borrow lasts through the whole call.

```nawa fragment
var data = owned Buffer of Byte(4096);
borrow mut data as view
    unsafe
        var got = c_read(view.pointer(), view.length);
    end
end
```

C must not keep, free or use the pointer later, and must not write outside the buffer: obligations the
compiler cannot check. A zero-length buffer gives an aligned non-null pointer that must not be used.

### Capacity and initialized length

Allocations are fully zeroed or filled, so there is no uninitialized part. When C writes `n` bytes into
a capacity, the program slices `buffer[0..<n]`; `n` from C must be checked against the capacity, and
slicing does that.

### Use after free and double free

For NAWA memory nothing changes: found with `--check-memory` while the block is held. Freed owned
buffers are held too in programs that use foreign slices. Foreign memory has no lifetime tracking.

## 5. What the compiler cannot protect

A wrong signature; a length or lifetime C does not honour; C keeping or writing a pointer; C freeing
NAWA memory; threads made by C; exceptions or `longjmp` through NAWA frames; a blocking call, which
stops all tasks because they share one thread. `unsafe` marks where to look; it is not a sandbox.

## 6. Compatibility

Every addition is a new name under `Nawa.FFI` or a method that does not exist today. Existing
`external` declarations keep their meaning. Fixing defects 1 and 3 changes behaviour that is wrong
today: an argument value seen by C, and a run-time error instead of an invalid `Char`. NIR version 5 is
kept: the new operations are calls of natives by name.
