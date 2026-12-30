# NIR module format

[English](NIR-MODULE.md) | [العربية](../ar/NIR-MODULE.md)

**Current version: 5.** Code: `selfhost/ModuleWriter.nw` (writer) and `src/module.rs` (reader, checker
and bytecode).

## Purpose

The file that carries a compiled program from the front end written in NAWA to the Rust VM. `nawa
file.nw` uses it internally; `nawa run-module` (experimental) runs a saved one.

```
file.nw ──► NAWA front end (loader → checker → NIR) ──► file.nwm ──► Rust: read → check → bytecode → VM
```

```
nawa selfhost/module.nw lib/Nawa app.nw app.nwm
nawa run-module app.nwm
nawa selfhost/module.nw lib/Nawa app.nw tests.nwm test
nawa run-module --test tests.nwm
```

## History

| Version | Added |
| --- | --- |
| 1 | functions, registers, blocks, instructions |
| 2 | classes, records, interfaces, invariants |
| 3 | the entry point is `@script`, a name no program can write |
| 4 | `mark` lines, used by the REPL |
| 5 | `newpacked`: arrays of a sized element type |

A reader accepts **its own version only**; there is no backward or forward compatibility. Build
`nawa` and `nawa-front` from the same sources.

## Structure

UTF-8 text, one item per line, fields separated by tabs. Names are declared before use.

```
nawa-module   5
file          path/to/main.nw
iface         Name
class         Name      Parent|-     true|false (record)
static        Name      type
in            ClassName
field         ...
method        FunctionName|-
meets         InterfaceName
invariant     FunctionName
function      name      params       returns     ...
shown         name used in stack traces
regs          type      type         ...
local         name      type
block
i             line      target|-     operation   arguments...
end           line      kind         arguments...
mark          block     name
test          start-function         name
end-module    number-of-functions
```

The entry function is `@script`; it takes nothing and returns nothing. Only functions and classes the
program reaches are written.

## Types

`i64`, `u64`, `f64`, `f32`, `bool`, `char`, `dec`, `str`, `void`, `any`, objects and interfaces by
name, and composed `array`, `map`, `tuple`, `fn` and `opt` types, as in [NIR](NIR.md). Tuple and
function types are limited to 256 parts.

## Instructions

| Group | Operations |
| --- | --- |
| Values and locals | `const` `load` `store` `clear` `loadstatic` `storestatic` |
| Arithmetic | `binary` (`add sub mul div rem pow bitand bitor bitxor shl shr eq ne lt le gt ge`), `unary` (`neg not bitnot`), `convert`, `astext`, `concat`, `fit` |
| Collections | `newlist` `newarray` `newpacked` `newtuple` `tupleget` `newmap` `index` `setindex` `slice` `length` |
| Objects | `new` `getfield` `setfield` `isa` `wrap` `unwrap` `nothing` `checkinvariant` |
| Calls | `call` `closure` `callvalue` `virtual` `interface` `native` |
| Checks | `check` (`require ensure invariant assert step`), `checkequal` |
| Errors | `caught` `holdtrace` `restoretrace` |

Block endings: `jump`, `branch`, `ret`, `missingreturn`, `throw`, `rethrow`, `invoke` (a call with a
normal and an error exit).

**Native references:** `native` names a function of the runtime. `src/natives.rs` holds the signature
of every one, and the checker compares. `Tasks` natives need function values and are checked with
them.

## Reading in three steps

Each step has its own Rust type, so none can be skipped.

| Step | Guarantees |
| --- | --- |
| `read` → `Unchecked` | well-formed lines, sizes within limits |
| `check` → `Checked` | types, registers, calls, class hierarchy and native signatures agree |
| `bytecode` | what the VM runs |

A **malformed** file is refused with `module line N: ...` or `the module is not valid: ...`; it must
never make the reader panic.

## Resource limits

| Limit | Value |
| --- | --- |
| File size | 64 MiB |
| Source files | 10,000 |
| Functions | 50,000 |
| Registers (and locals) per function | 100,000 |
| Blocks per function | 50,000 |
| Instructions in a module | 2,000,000 |
| Blocks × (registers + locals), summed | 200,000,000 |
| Parts of a tuple or parameters | 256 |
| Classes, interfaces, statics | 2,000 each |
| Members of one class | 1,000 |
| Source file quoted in an error | 16 MiB |

## Source paths and diagnostics

A module names source files and may come from anywhere. **By default no file is read**: an error shows
file and line only. `nawa run-module --sources <folder>` (repeatable) allows quoting. A file is read
only if it is a regular `.nw` file within 16 MiB whose path is inside the folder both as written
(checked before touching the file system) and after following symbolic links. File and function names
with control characters are refused.

## Determinism and bootstrap

The same sources and the same library paths give a byte-identical module. The front end written as a
module writes itself, generation after generation, byte for byte (`tests/bootstrap.rs`). Library
paths are stored as given, so identity depends on them.

## Security

**An accepted module is well-formed. It is NOT sandboxed and NOT safe to run when it comes from an
untrusted source.** It can do everything a NAWA program can: read and write files, start programs,
loop forever and use memory. The checker does not verify the argument types of an interface call, nor
that `unwrap` followed an `is` check; the VM reports an error instead. Testing with thousands of
damaged files found no panic, which is encouraging and not a guarantee.
