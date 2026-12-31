# NAWA Systems

[English](SYSTEMS.md) | [العربية](../ar/SYSTEMS.md)

Systems features: sized types, manual memory and calls into C. **For built programs only**
(`nawa build` or `nawac`), on x86-64 Windows and Linux. The VM and the REPL refuse them with a
message. They are implemented in the NAWA front end only.

A complete example: `examples/systems/reading.nw`. Sizes and alignment are in `selfhost/Target.nw`.
x86-64 is the only supported and tested target.

## 1. Native types

```
import Nawa.Types.*;

native record Header(kind as Byte, size as UnsignedInteger32);
```

A `native record` is an ordinary `record` (fields given once, compared and printed by value) whose
fields have a size and a C layout.

| Type | Size = alignment |
| --- | --- |
| `Bool`, `Byte`, `Int8`, `AnsiCharacter` | 1 |
| `Short`, `Word`, `WideCharacter` | 2 |
| `Int32`, `UnsignedInteger32`, `Float32`, `Char` | 4 |
| `Int`, `UnsignedInteger64`, `Float` | 8 |

- Each field is aligned; the record's size is a multiple of its largest alignment.
- Not allowed: `String`, `Array`, classes, a record without fields, with `of`, or containing itself.
- `?` is allowed for pointers only (stored as 0 for null), not for numbers or records.
- `Int8` is -128 to 127 and also works as an ordinary number on the VM.

```
Memory.sizeOf of Header()           // 8
Memory.alignOf of Header()          // 4
Memory.offsetOf of Header("size")   // 4
```

These are computed at build time and do not accept a generic type.

`tests/native.rs` compares the layout with a C program (`tests/native/layout.c`) on both systems.

## 2. Pointers and Slice

| Written | Meaning |
| --- | --- |
| `Pointer of T` | Address of a value of type `T`. Never null |
| `Pointer? of T` | The pointer itself may be null |
| `RawPointer`, `RawPointer?` | An address without a type |
| `Slice of T` | Address of the first element and the number of elements |
| `Slice? of T` | The slice itself may be null |

`T` is a native type: a number, `Bool`, `Char`, a `native record` or a pointer. `Pointer of Int32?`
is an error, because a value in native memory cannot be null.

A nullable one is not used before a check, like any `?` type:

```
function first(values as Slice? of Int32) as Int
    if values == null then
        return -1;                // there is no slice
    end
    if values.length == 0 then
        return 0;                 // present and empty: not null
    end
    unsafe
        return values[0];
    end
end
```

| Operation | Needs `unsafe` |
| --- | --- |
| `p.read()`, `p.write(v)` | yes |
| `p.offset(n)` (in elements), `p.raw()` | no |
| `s[i]` read and write, `s.fill(v)`, `s.copyFrom(t)` | yes |
| `s.length`, `s[a..<b]`, `s.at(i)`, `s.pointer()` | no |
| `r.offset(bytes)` | no |
| `Memory.allocate`, `free`, `cast`, calling `external` | yes |

- Every access through a slice is bounds-checked. Access through a pointer is not.
- `==` compares addresses (and lengths for slices).
- A pointer is 8 bytes and a slice 16; they are values, not objects. `at`, `offset`, `pointer` and
  slicing do not allocate. See [Native representation](NATIVE-REPRESENTATION.md).
- They are not created with `new`.
- In a `native record` or slice a pointer is the 8-byte address, 0 meaning null. A slice is **not**
  stored in native memory and does not cross into C: pass `s.pointer()` and `s.length`.

## 3. Manual memory and unsafe

```
unsafe
    var block = Memory.allocate of Int32(10);   // Slice of Int32
    defer Memory.free(block);
    block[0] = 100;
    var p = block.pointer();
    var value = p.read();
end
```

| Operation | What it does |
| --- | --- |
| `Memory.allocate of T(n)` | n elements filled with zeros. Never null: failure is a runtime error |
| `Memory.allocate of T(n, value)` | filled with `value`. **Required** when `T` contains a non-null pointer |
| `Memory.free(x)` | frees what `allocate` returned |
| `Memory.copy(to, from)` | copies all of `from` to the start of `to`; overlap is allowed |
| `Memory.fill(x, v)` | fills a slice |
| `Memory.addressOf(s[i])` | pointer to an element. **Slice elements only**, not local variables |
| `Memory.cast of T(raw)` | `RawPointer` to `Pointer of T`, with an alignment check |

- A negative `n` or too large a size is an error. `n = 0` gives an empty non-null slice, freed like
  any other.
- `Memory.limit` includes manual memory.
- **Ownership:** who allocates frees. Passing a pointer or slice moves nothing and the compiler does
  not track it. For tracked ownership use [OwnedBuffer](OWNERSHIP.md).
- **Lifetime:** bounds checks are **not** lifetime checks. A slice of freed memory keeps valid bounds
  and invalid data.
- The GC does not look inside manual blocks, and GC references cannot be put there.

Use `unsafe ... end` or `unsafe function`. An `unsafe function` is called only inside `unsafe` and
cannot be passed as a value. An ordinary function may contain `unsafe`; its correctness is its
author's responsibility.

### Undefined behaviour

Without `--check-memory`: reading or writing after `free`; a pointer moved outside its block
(`offset`, or `Memory.cast` to a larger type); a wrong address returned by C; C writing the same
memory at the same time.

Always reported: slice bounds, null, and freeing what is not the start of a live block. But a pointer
does not carry the identity of its allocation: if the address was reused, freeing the old pointer
frees the new block silently. See [Memory model](MEMORY-MODEL.md).

## 4. Checking memory errors

```
nawa build app.nw --check-memory
```

(or `NAWA_CHECK_MEMORY=1` at build time, which also works with `nawac`.)

- Every read, write and copy looks up its address: `use after free` with where it was freed, or
  `not inside allocated memory`.
- `double free` with where the first one was, while the block is still held for checking (the last
  16 MB freed).
- On successful exit: a list of leaks (size, count, where allocated) on stderr. The exit code does not
  change; not shown with `Env.exit`.
- Much slower. Without it there is no cost.

## 5. FFI: calling C

```
external function abs(v as Int32) as Int32;
external function sum(values as Pointer of Int32, count as Int) as Int;
```

```
nawa build app.nw --link sum.o        # object file or library
nawa build app.nw --link m            # a library by name: -lm
```

- The function name is the C symbol. Calls are always inside `unsafe`.

| NAWA | C |
| --- | --- |
| `Int8` / `Byte` | `int8_t` / `uint8_t` |
| `Short` / `Word` | `int16_t` / `uint16_t` |
| `Int32` / `UnsignedInteger32` | `int32_t` / `uint32_t` |
| `Int` / `UnsignedInteger64` | `int64_t` / `uint64_t` |
| `Bool` | `bool` |
| `Float32` / `Float` | `float` / `double` |
| `AnsiCharacter` / `WideCharacter` / `Char` | `char` / `char16_t` / `char32_t` |
| `Pointer` / `RawPointer` (and `?`) | pointer (`?` = may be `NULL`) |

- C's `int` is `Int32`; C's `long` is 8 bytes on Linux and 4 on Windows.
- A non-null return type receiving `NULL` is an error.
- A `native record` is passed **by pointer** only.
- Not supported: `String` or `Slice` directly, structs by value, callbacks, varargs, run-time loading,
  exporting NAWA to C.
- C buffers its own printing, so the order of `printf` and `echo!` may differ.
- A wrong `external` signature is undefined behaviour: the compiler cannot check it.

## 6. Known defects

Found by the FFI audit, not yet fixed ([details](FFI-RFC.md)):

- `--check-memory` rejects reading memory that C owns.
- An `AnsiCharacter` argument is not sign-extended: C sees 233 instead of -23 for the byte 0xE9.
- A `Char` from C or native memory is not validated.
