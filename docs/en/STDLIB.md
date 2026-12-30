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
| `Nawa.Math` | `Math.abs` `min` `max` `sqrt` `approxEqual` |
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
| `Nawa.Types.*` | sized types (`Byte`, `Int32`, `Float32`, ...) |

Without an import: `Console.writeLine` / `readLine` / `error`, `Memory.collect` / `used` / `owned` /
`limit`, string and array functions, `Set of T`, `Result of T`, `Channel`, `spawn` and `Scheduler`.

`Decimal` is a built-in type. File functions report failure by returning `null` or `false`; they do not
throw. Examples are in the [guide](GUIDE.md#18-standard-library).

For every signature, read the sources in `lib/Nawa`; a generated reference does not exist yet.
