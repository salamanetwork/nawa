# Standard library and ecosystem

[English](STDLIB.md) | [العربية](../ar/STDLIB.md)

## Three layers

| Layer | What | Where |
| --- | --- | --- |
| Built in | basic types, strings, collections, `Console`, `Memory`, `Result` | `lib/Nawa/Core.nw`, always loaded |
| `Nawa.*` library | the modules below, shipped with the compiler | `lib/Nawa` |
| Separate projects | NAWA Standard Library, NDL, package registry | other repositories, early and not public |

A function marked `native` in `lib/Nawa` is implemented by the runtime (Rust). Third-party libraries
are ordinary `.nw` files copied next to your program; there is **no package manager**. Native C
libraries are used with `external function` and `--link` ([Systems](SYSTEMS.md)).

## Modules

`Nawa.` is reserved for the shipped library. Names not in this table do not exist yet.

| Import | Contents |
| --- | --- |
| `Nawa.IO` | `echo!` |
| `Nawa.Math` | `Math.abs` `min` `max` `sqrt` `approxEqual` `sin` `cos` `tan` `asin` `acos` `atan` `atan2` `isNaN` `isInfinite` `isFinite` `checkedAdd` `checkedSub` `checkedMul` `checkedDiv` `checkedNeg` `checkedToInt` |
| `Nawa.File` | `File.read` `write` `append` `lines` `readBytes` `writeBytes` `exists` `delete` |
| `Nawa.Directory` | `Directory.list` `create` `delete` (empty only) `exists` |
| `Nawa.Path` | `Path.join` `name` `stem` `extension` `parent` |
| `Nawa.Process` | `Process.run(program, args, timeout)` |
| `Nawa.Env` | `Env.get` `exit` |
| `Nawa.Time` | `Time.now` `sleep` |
| `Nawa.Random` | `Random(seed)`, `between`, `shuffle` (not for secrets) |
| `Nawa.Text` | `StringBuilder` |
| `Nawa.Json` | `Json.parse`, `write`, `pretty`, `Serializable` |
| `Nawa.Event` | `Event of T` |
| `Nawa.FFI` | text to and from C, `FFI.slice`, `FfiError` (built programs) |
| `Nawa.ReadOnly` | [read-only views](READ-ONLY.md) of arrays, maps and sets |
| `Nawa.Types.*` | sized types (`Byte`, `Int32`, `Float32`, ...) |

Without an import: `Console.writeLine` / `readLine` / `error`, `Memory.collect` / `used` / `owned` /
`limit`, string and array functions, `Set of T`, `Result of T`, `Channel`, `spawn` and `Scheduler`.

`Decimal` is a built-in type. File functions report failure by returning `null` or `false`; they do not
throw. Examples are in the [guide](GUIDE.md#18-standard-library).

For every signature, read the sources in `lib/Nawa`; a generated reference does not exist yet. New library
declarations are documented with `///` as the [documentation comments](DOCUMENTATION-COMMENTS.md) say.

### Math details

- Angles are in radians. `sqrt` of a negative number and `asin` / `acos` outside -1 to 1 stop the program.
  `sin`, `tan`, `atan` and `atan2` keep the sign of zero. NaN goes in and NaN comes out.
- The results come from the platform's math library: compare them with `approxEqual`, not `==`.
- `checked...` functions give `null` where the plain operator would stop the program (overflow,
  division by 0, a `Float` that no `Int` holds): `Math.checkedAdd(a, b) ?? 0`. The plain operators are
  unchanged. They are for `Int`, and are in the front end written in Nawa.
- There is no big integer type; that is future work.

## Nawa.FFI

For built programs. `Byte` and `Word` need `import Nawa.Types.*;`. Same on Linux and Windows. The VM
refuses a program that uses it. See [Systems](SYSTEMS.md#6-text-both-ways).

| Function | Parameters and result | Ownership and lifetime | Errors | `unsafe` |
| --- | --- | --- | --- | --- |
| `FFI.utf8Length(text)` | `String` to the number of UTF-8 bytes, no terminator | nothing allocated | none | no |
| `FFI.utf8(text)` | `Slice of Byte`, no terminator; U+0000 is kept | allocated: `Memory.free` | out of memory is fatal | yes |
| `FFI.cString(text)` | `Slice of Byte`, UTF-8 and a 0 | allocated: `Memory.free` | `FfiError` for a U+0000 | yes |
| `FFI.utf16CString(text)` | `Slice of Word`, UTF-16 and a 0 | allocated: `Memory.free` | `FfiError` for a U+0000 | yes |
| `FFI.textFromUtf8(data)` | all of a `Slice of Byte` to a new `String` | `data` stays yours | `FfiError`: not UTF-8 | yes |
| `FFI.textFromForeignUtf8(f)` | all of a `ForeignSlice of Byte` to a new `String`, U+0000 kept | copied; frees nothing | `FfiError`: not UTF-8 | yes |
| `FFI.textFromCString(p, limit)` | a `Pointer of Byte`, at most `limit` bytes with the 0 | copied; frees nothing | `FfiError`: no 0, not UTF-8, negative limit | yes |
| `FFI.textFromUtf16CString(p, limit)` | the same for `Pointer of Word`; `limit` counts code units | copied; frees nothing | `FfiError`: no 0, a lone surrogate, negative limit | yes |
| `FFI.slice of T(p, length)` | a `Pointer of T` and a count to a `ForeignSlice of T` | never owns; C's memory must outlive it | a bad length or alignment, or NAWA's own memory, is fatal | yes |

- `FfiError` inherits `Error`. It reports refused conversions only.
- A wrong address or a wrong length is undefined behaviour in ordinary builds.
- `ForeignSlice` operations are listed in [Systems](SYSTEMS.md#7-memory-that-c-owns).

```
import Nawa.FFI;
external function strlen(text as Pointer of Byte) as Int;

unsafe function lengthInC(text as String) as Int throws FfiError
    var made = FFI.cString(text);
    defer Memory.free(made);
    return strlen(made.pointer());
end
```

A complete program: `examples/systems/ffi.nw`.
