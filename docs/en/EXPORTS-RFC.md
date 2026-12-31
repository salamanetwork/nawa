# FFI Phase 2: exports and object files (design)

[English](EXPORTS-RFC.md) | [العربية](../ar/EXPORTS-RFC.md)

**Status: approved (31 December 2026), being implemented in the steps of [the plan](EXPORTS-PLAN.md).**
Until a step is marked done there, what it describes is not available. The decisions are in section 8.

## 1. What exists today

| Part | Today | What it means for exports |
| --- | --- | --- |
| Front end | `external function` imports a C function. No top-level visibility: every name is visible | A way to mark an exported function is needed |
| LLVM IR | `selfhost/Llvm.nw` writes every NAWA function as `internal`; the only definition seen outside is `main` | Exports are new wrappers; nothing becomes visible by accident |
| `main` | Calls the runtime's start, registers sources, stack, roots, tasks, classes, names and constants, runs the statics, the top-level statements and `main`, then waits for tasks and finishes | A library needs the same setup without `main` of NAWA |
| Runtime | A Rust static library inside `nawa`. Heap and tasks are per thread; memory tables and globals are per process | One owner thread |
| Errors | A fatal error prints and ends the process. `throws` is checked by the compiler: an error cannot leave a function that does not declare it | Fatal errors have no way back into C |
| Stack | The runtime raises the process stack limit and computes the call floor for the program's own thread | Both are wrong inside a host |
| Build | `nawa build` gives IR and runtime to Clang in one step; `--emit-llvm` writes IR; `nawa setup` writes the runtime and `clang.args` | Object output is one more Clang mode |

One experiment (Linux, Clang 18, a one-line program built as a shared library): 1976 symbols are exported,
171 of them the runtime's `nawa_rt_*`. With `-Wl,--exclude-libs,ALL` only `main` is left. So a shared
library needs the runtime hidden on purpose, or two NAWA libraries (or a library and a program) could bind
to each other's runtime. Windows was not tried.

## 2. Exported functions

### 2.1 Syntax (needs approval)

Recommended, using the existing attribute syntax:

```text
@export
function add(a as Int32, b as Int32) as Int32
    return a + b;
end

@export("vec_length")
function length(v as Pointer of Vec) as Float
    unsafe
        return Math.sqrt(v.x * v.x + v.y * v.y);
    end
end
```

| Alternative | For | Against |
| --- | --- | --- |
| A. `@export`, `@export("name")` (recommended) | no new keyword; old code unaffected | an attribute that changes the output, unlike today's |
| B. `export function add(...)` and `export "name" function ...` | reads like `external function` | a new keyword or contextual word |
| C. a list given to the build: `--export add` | no language change | the source does not say what is public; signatures drift |

### 2.2 Rules

- Only a top-level function: not a method, lambda, `async`, generic, or with defaults or `params`.
- It does not declare `throws`. The compiler already forces it to catch what it calls.
- Parameters and result are the C types of [the ABI](FFI-ABI.md#2-types): numbers, `Bool`, characters,
  `Pointer of T`, `Pointer? of T`, `RawPointer`, where `T` is a number or a `native record`; or no result.
  `String`, `Array`, objects, slices, `ForeignSlice`, buffers, function values, tuples and records by value
  are refused: a garbage-collected object never crosses.
- A buffer arrives as a pointer and a length, and the function makes a `ForeignSlice` of it.
- A non-null `Pointer` parameter that receives NULL is a fatal error, checked on entry. Use `Pointer? of T`
  when NULL is a valid argument.
- Calling convention: the platform's C convention only. Narrow values are extended as for imports.

### 2.3 Names

The symbol is the function's name, or the text given to `@export`. No mangling. Refused at compile time:
two exports with one symbol; a symbol that is also an `external`; `main`; names starting `nawa` or `_`;
C and C++ keywords (the header must compile); and the library's own `<lib>_init` and `<lib>_shutdown`.
Collisions with symbols of the host or of other libraries are found by the linker, or not at all: the
advice is a prefix per library.

### 2.4 Pointers that go out

A pointer returned to C is manual memory (`Memory.allocate`) or memory the host gave. Never memory of a
managed object or of an `OwnedBuffer`. Who frees is part of each function's contract: NAWA memory is freed
by an exported NAWA function, never by C's `free`. The compiler cannot prove this for every pointer; it is
documented as the programmer's duty, and `--check-memory` reports leaks at shutdown.

A pointer that comes in may point to C memory or back into NAWA memory. `p.read()` with checks accepts only
NAWA memory, and `FFI.slice` accepts only foreign memory, so **a function must know which it expects**.
This is a real limit of Phase 2.

## 3. Object files

```text
nawa build lib.nw --emit-object -o lib.o          # lib.obj on Windows
nawa build lib.nw --emit-header lib.h
nawa setup runtime/                               # exists: the runtime library and clang.args
clang host.c lib.o runtime/libnawart.a ...        # the host links
```

- The compiler writes LLVM IR as now; `clang -c` makes ELF on Linux and COFF on Windows. NAWA writes no
  object files, linker or back end of its own.
- The object holds the program only. The runtime stays a separate static library.
- `--emit-object` accepts a file without `main`; a file that has `main` and exports is refused at first
  (one rule, no hidden second entry point). Existing commands and output are unchanged.
- `nawac` gets the same options through the same IR.

## 4. Libraries

| Form | Linux | Windows | When |
| --- | --- | --- | --- |
| Object + runtime library (two files) | `.o`, `.a` | `.obj`, `.lib` | first |
| Shared library | `.so` | `.dll` and import `.lib` | second |
| One merged static library | `.a` | `.lib` | later: needs `llvm-ar` or `lib.exe`, a new tool requirement |

- Shared: only `@export` functions, init and shutdown are visible (a version script on Linux, a `.def` or
  `dllexport` list on Windows). Everything else, the runtime included, is hidden. A test lists the symbols.
- The runtime must be position independent. It worked in the Linux experiment; Windows is to be verified.
- Header: `#include <stdint.h>`, `<stdbool.h>`, `<uchar.h>`; each `native record` used, fields in declared
  order, with `_Static_assert` on size; prototypes; `extern "C"` guards; comments saying which pointers may
  be NULL. Generated from the same checked signatures as the wrappers.
- `--link` works as today. The host must also link the system libraries of `clang.args`.

## 5. Start and end

### 5.1 Interface (needs approval)

```c
/* 0: ready. 1: was already ready. Negative: cannot start (shut down before, or another thread owns it) */
int32_t mylib_init(void);
/* 0: done. Negative: not initialized, wrong thread, or called from inside the library */
int32_t mylib_shutdown(void);
```

The prefix is the library's name (`--library-name`, by default the file's). A generic `nawa_init` would
collide between two libraries.

### 5.2 Rules

| Question | Phase 2 answer | If broken |
| --- | --- | --- |
| Use before `init` | not allowed | fatal, with the export's name |
| `init` twice | returns 1, does nothing; no counting | |
| `shutdown` twice, or `init` after `shutdown` | not supported | negative result; a later export call is fatal |
| Threads | the thread that called `init` owns the library | export from another thread: fatal; `init`/`shutdown`: negative |
| Reentrancy (an export calls C that calls an export) | not supported | fatal |
| Several NAWA libraries in one process | not supported, not tested. Two static runtimes fail to link | |
| Unloading (`dlclose`, `FreeLibrary`) | not supported: thread-local state and task stacks stay. Linux: linked `nodelete`; Windows: the module pins itself | |
| `fork` after `init` | not supported | undefined |

### 5.3 What `init` and each call do

- `init` does what `main` does before the program: sources, names, classes, constants, roots, tasks; then
  statics and top-level statements, once. It does **not** change the process stack limit or install signal
  handlers. It reads the real bounds of the calling thread (`pthread_getattr_np`,
  `GetCurrentThreadStackLimits`) for the 10,000-call and stack checks. A statement that fails is fatal.
- Each export is a wrapper: check state, thread and reentrancy; reset the call depth; call the function;
  run waiting tasks to the end; flush NAWA's output; return.
- Roots: only statics live between calls. Nothing managed is given out, so the host holds no root.
- Tasks: `spawn` works inside a call, and every task ends before the call returns. A task that never ends
  keeps the call from returning. No task runs between calls, and no timer or event fires then.
- `shutdown` waits for nothing new, flushes, reports leaks in a checked build, and marks the library dead.
  **It does not free the managed heap** in the first version; the operating system does at process exit.
  Freeing it needs a runtime teardown that does not exist.

## 6. Errors at the boundary

No NAWA error or unwinding crosses into C: exports cannot declare `throws`, and if an error still reaches a
wrapper it is a compiler defect and is fatal. A C++ exception or `longjmp` through NAWA frames stays
undefined.

Recoverable failures are ordinary results: the function catches and returns a code, or fills a `native
record` given by pointer. No implicit error channel is added.

**Fatal errors (needs a decision):** index out of bounds, overflow, failed `assert`, memory limit, and
similar.

| Option | Effect |
| --- | --- |
| A. End the host process (recommended for Phase 2) | what happens today; simple and honest; **a library can kill its host**, which must be stated in the header and documents |
| B. Return to the host with `setjmp`/`longjmp` | skips `defer`, leaves locks and runtime state broken. Rejected |
| C. Unwinding to the wrapper, then a status code | correct, but needs cleanup on unwinding in the whole compiler and runtime: a milestone of its own |
| D. A host function called before ending | needs callbacks, which are not approved |

`Env.exit` in a library is refused at compile time (needs approval).

## 7. Safety and compatibility

- Programs that do not export build as today; `@export` in an ordinary `nawa build` or on the VM is refused,
  not ignored.
- C can break every guarantee: a wrong length, a freed pointer, a wrong thread inside one call. NAWA checks
  what it can see, named above.
- `NAWA_MAX_MEMORY` and `Memory.limit` count NAWA's memory only, not the host's.
- NAWA's output and C's `stdout` are buffered separately.
- Licensing is unchanged: MIT OR Apache-2.0. The pending runtime linking exception matters more once
  others ship libraries with the runtime inside ([RFC](RUNTIME-EXCEPTION-RFC.md)).

## 8. Decisions

Taken at the architectural review that authorized Phase 2. Where the text above says "recommended" or
"needs approval", this section settles it.

1. Syntax: `@export` and `@export("c_name")`. Only marked top-level functions are visible.
2. Fatal errors end the host process. Accepted for this experimental ABI, **not as the final answer**: the
   header and the documents must say it plainly, and no fatal error becomes `0` or `NULL`. No
   `setjmp`/`longjmp`. Recovery is a [milestone of its own](ROADMAP.md), not part of Phase 2.
3. Explicit `init` and `shutdown`. One owner thread and one NAWA library per process. No reentrancy, no
   second `init`, no unloading.
4. Unsupported signatures are refused; so are `main` together with exports and `Env.exit` in a library.
5. Object file and header first, then `.so` and DLL. One merged static library stays deferred.
6. NIR stays at version 5. A library linked with a runtime it was not made for must fail to link; the NIR
   version alone does not say that.
