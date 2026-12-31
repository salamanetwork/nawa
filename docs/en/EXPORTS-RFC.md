# Libraries for C: exports, object files, shared libraries

[English](EXPORTS-RFC.md) | [العربية](../ar/EXPORTS-RFC.md)

**Status: implemented (FFI Phase 2, 31 December 2026), experimental, waiting for the independent review.**
A C program can call NAWA functions. The types are those of [the C ABI](FFI-ABI.md). A working library and
host for Linux and Windows are in [examples/clibrary](../../examples/clibrary/README.md).

> **A fatal NAWA error ends the whole host process**: an index out of bounds, an overflow, a failed
> `assert`, the memory limit, a stack overflow, a misused library. No fatal error becomes `0` or `NULL`.
> This is accepted for the experimental ABI and is not the final answer; see the milestone "Recoverable
> library errors and runtime teardown" in the [roadmap](ROADMAP.md).

## 1. Exporting

```text
@export
function add(a as Int32, b as Int32) as Int32
    return a + b;
end

@export("vec_length")
function length(v as Pointer of Vec) as Float
    unsafe
        var one = v.read();
        return Math.sqrt(one.x * one.x + one.y * one.y);
    end
end
```

Only a function marked `@export` can be called from C. Every other function stays internal.

| Allowed | Refused, with a message |
| --- | --- |
| top-level functions | methods, lambdas, generic functions |
| parameters: numbers, `Bool`, characters, `Pointer of T`, `Pointer? of T`, `RawPointer` (`T`: a number, a pointer or a `native record`) | `String`, `Array`, objects, slices, `ForeignSlice`, buffers, tuples, records by value, function values, `Int?` |
| result: one of the same, or nothing | `throws`, `take`, `ref`, `borrow`, defaults, `params` |

The symbol is the function's name, or the text of `@export("...")`. It must be a C name (ASCII letters,
digits, `_`). Refused: two exports with one symbol; the symbol of an `external function`; `<lib>_init` and
`<lib>_shutdown`; and the names below.

| Refused as a symbol, record name or field | Why |
| --- | --- |
| starts with `_` or `nawa` | kept for the runtime |
| has `__` | reserved in C++ |
| a keyword of C or C++, a name the header's own includes define, `linux`, `unix` | the header would not compile |
| a `<stdint.h>` macro (`INT32_MAX`, `UINT64_C`, `SIZE_MAX`, ...) | the header would not compile |
| symbols and records only: a function of the ISO C library (`strcpy`, `printf`, ...), a name the runtime imports or defines (`read`, `write`, `socket`, ...), `pthread_*` | it would be called in place of the real one |
| fields only: the name of a record of the header | the header would not be C++ |

A symbol is never renamed for you: choose another with `@export("...")`. A **parameter** name is only
documentation, so one that C cannot have (a refused word, the name of a record of the header, not a C name)
is written as `argumentN`, `N` being its position from 0, with `_` added until no other parameter or record
has that name. A collision with another library of the host is found by the linker, or not at all: give each
library a prefix.

A library has at least one export, no `main`, and no `Env.exit` that any of its code can reach. `@export`
in an ordinary `nawa build`, on the VM, in the REPL or in `nawa test` is an error, not ignored. Libraries
are built by the front end written in NAWA; the legacy front end refuses the attribute.

## 2. Building

```text
nawa build lib.nw --emit-object [-o lib.o] [--emit-header lib.h]
nawa build lib.nw --shared [-o liblib.so] [--emit-header lib.h] [--link <library>]
nawa build lib.nw --emit-header lib.h
    [--library-name <name>] [--no-source] [--check-memory]
```

| Option | Makes | Default name |
| --- | --- | --- |
| `--emit-object` | an ELF object (Linux) or COFF object (Windows), without the runtime | `<file>.o`, `<file>.obj` |
| `--shared` | a `.so`, or a `.dll` with its import `.lib`, with the runtime inside | `lib<name>.so`, `<name>.dll` |
| `--emit-header` alone | the header only, no object and no program | as given |

`--library-name` sets the prefix of `init` and `shutdown` (default: the file's name). The header and the
object come from the same checked declarations when asked for in one command. `nawac` takes the same
options after `nawa setup`. Refused: `--emit-object` with `--shared`; `--link` without `--shared`;
`--emit-llvm` with any of these; `-o` with a header alone; an output that would overwrite the source.

### Linking a host with the object

```sh
nawa setup runtime
clang host.c lib.o runtime/libnawart.a $(cat runtime/host.args) -o host        # Linux
```

```powershell
clang host.c lib.obj runtime\nawart.lib @(Get-Content runtime\host.args) -o host.exe   # Windows
```

`nawa setup` writes two argument files, one argument per line. **A C host uses `host.args`**: the system
libraries the runtime needs (and, on Windows, its C library form). `clang.args` is for linking a NAWA
program (`nawac`) and also sets that program's 64 MB stack on Windows, which is not a host's concern.
Libraries named by `external function` are linked by the host too.

**The runtime must be the one of the compiler that made the object.** The object names a symbol
`nawa_rt_abi_<hash>`, where the hash comes from the runtime's sources and the version. With any other
runtime the link fails with that symbol undefined, instead of linking and corrupting memory.

### Shared libraries

Only the exports, `<lib>_init` and `<lib>_shutdown` are visible; the runtime is hidden inside. Everything
the library calls must be found when it is linked: give the libraries of its `external function`s with
`--link`. A shared library cannot call a function that only the host program has.

## 3. The C interface

```c
int32_t mylib_init(void);
int32_t mylib_shutdown(void);
```

| Code | Name | Meaning |
| --- | --- | --- |
| 0 | `NAWA_OK` | done |
| 1 | `NAWA_ALREADY_INITIALIZED` | `init` again on the owner thread: nothing done |
| -1 | `NAWA_NOT_INITIALIZED` | `shutdown` before `init` |
| -2 | `NAWA_WRONG_THREAD` | another thread owns the library |
| -3 | `NAWA_REENTRANT` | called while the library is starting, running a call or shutting down |
| -4 | `NAWA_SHUT_DOWN` | the library was shut down; it cannot start again |
| -5 | `NAWA_NO_STACK` | too little stack left on this thread; nothing was taken, another thread may try |

States: uninitialized, initializing, ready, active (inside an export), shutting down, shut down. State and
owner change in one atomic step, so two threads that call `init` at once get one `NAWA_OK`.

| Question | Answer |
| --- | --- |
| Threads | The thread that called `init` owns the library. If it ends, no other thread takes its place, even one the system gives the same identifier |
| An export before `init`, after `shutdown`, from another thread, or from inside a call | fatal: the signature has no room for a code |
| Several NAWA libraries in one process | not supported. Two static runtimes do not link |
| Unloading (`dlclose`, `FreeLibrary`) | not supported. A shared library stays loaded (`-z nodelete`; on Windows it pins itself). An object linked into the host's own shared library gets no such protection on Linux: link that library with `-Wl,-z,nodelete` |
| `fork` after `init` | not supported |

**`init`** sets up the runtime, then runs static fields and the file's top-level statements, once. Tasks they
start are finished before it returns. It does not change the process's stack limit or signal handlers.

**Stack.** NAWA runs on the host thread's own stack and reads its real bounds. It keeps a quarter of a small
stack (at most 1 MB) for the runtime, and reports "stack overflow" at that line. In the tested configuration
(x86-64 Linux, Windows) a thread needed about 96 KB of stack; that is an observation, not a guarantee.
Deep recursion needs a larger thread.

**Each call** checks the state and the thread, checks NULL for every non-null pointer and the range of
`WideCharacter` and `Char`, runs the function, finishes its tasks, flushes NAWA's output and returns. A task
that never ends keeps the call from returning. No task runs between calls.

**`shutdown`** flushes, reports leaks in a `--check-memory` build, and marks the library dead. **It does not
free the heap**; the operating system does when the process ends.

## 4. Memory and ownership

- A garbage-collected object never crosses. Only statics keep objects alive between calls; the host holds no
  root.
- A buffer of the host arrives as a pointer and a length; `FFI.slice` sees it. It stays the host's.
- A pointer that goes out is manual memory (`Memory.allocate`) or memory the host gave. **NAWA memory is
  freed by a function of the library**, never by `free()`. Each export should say who frees what; the
  compiler cannot prove it.
- `FFI.slice` accepts only foreign memory, and `p.read()` with checks only memory NAWA knows or memory C
  gave. A function must know which it expects: memory from `Memory.allocate` that comes back cannot be
  given to `FFI.slice`.
- The header's comments say which pointers may be NULL. A `native record` appears in the header with
  assertions on its size, alignment and the offset of every field.
- `NAWA_MAX_MEMORY` and `Memory.limit` count NAWA's memory only.

## 5. Errors

Exports cannot say `throws`, and no error or unwinding crosses into C. A recoverable failure is caught inside
and is an ordinary result: a status code, or a field of a record the host gave. A C++ exception or `longjmp`
through NAWA's frames is undefined behavior. An `external` C function that itself ends the process is
outside what NAWA can guarantee.

## 6. Decisions

1. Syntax `@export` / `@export("c_name")`.
2. Fatal errors end the host, for this experimental ABI only. No `setjmp`/`longjmp`.
3. Explicit `init`/`shutdown`; one owner thread and one library per process; no reentrancy, no second
   `init`, no unloading.
4. Unsupported signatures, `main` with exports and `Env.exit` are refused.
5. NIR stays at version 5; the runtime is named by a hash in a symbol.
6. One merged static library, callbacks, structs by value, variadic exports and run-time loading are not
   part of this phase.
