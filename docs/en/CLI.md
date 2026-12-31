# Command line reference

[English](CLI.md) | [العربية](../ar/CLI.md)

## Form

```text
nawa [--warnings | --warnings-as-errors] [--legacy-front | --new-front] [command] [arguments]
```

The two option groups are written **before** the command, in that order.

## Commands

| Command | What it does |
| --- | --- |
| `nawa` or `nawa repl` | Interactive session. Inside it: `:help`, `:reset`, `:quit` |
| `nawa <file.nw> [arguments]` | Run the program; the arguments reach `main` as `args` |
| `nawa test <file.nw>` | Run the `test` blocks |
| `nawa build <file.nw> [-o name] [options]` | Make a native executable. Needs `clang` |
| `nawa build <lib.nw> --emit-object \| --shared \| --emit-header <file.h>` | A library for C from the [`@export`](EXPORTS-RFC.md) functions |
| `nawa link <file.ll> -o name` | Give ready LLVM IR (from the compiler written in NAWA) to `clang` with the runtime |
| `nawa setup [folder]` | Write the library and runtime that `nawac` needs (default `~/.nawa`) |
| `nawa ir <file.nw>` | Print the NIR of the named functions (legacy front end) |
| `nawa tokens <file.nw>` | Print the tokens, one per line |
| `nawa run-module [--test] [--sources <folder>]... <module.nwm> [arguments]` | Experimental: run a [NIR module](NIR-MODULE.md) |
| `nawa --version`, `-V` | Version and which front end is used |
| `nawa --help`, `-h` | Usage |

`nawa` also has compiler-inspection commands used by the tests that compare the two front ends:
`expressions`, `statements`, `tree`, `linked`, `declarations`, `checked`, `prepared`. Their output
is not a stable interface.

## Options of build

| Option | Meaning |
| --- | --- |
| `-o name` | Name of the executable |
| `--emit-llvm` | Write the LLVM IR |
| `--no-source` | Do not keep source lines in the executable (errors show file and line only) |
| `--check-memory` | Check manual (`unsafe`) memory and [owned buffers](OWNERSHIP.md) at run time. Slower. See [Systems](SYSTEMS.md) |
| `--link <library>` | Link an object file or library for `external function` (`--link sum.o`, `--link m`) |
| `--emit-object` | The library's object file (`.o`, `.obj`), without the runtime |
| `--shared` | A shared library (`.so`, or `.dll` and `.lib`) |
| `--emit-header <file.h>` | The library's C header |
| `--library-name <name>` | Prefix of `init` and `shutdown` (default: the file's name) |

## Front ends

The default is the front end **written in NAWA** (`nawa-front`, next to `nawa`). `--legacy-front`
selects the one written in Rust (Stage 0), which is kept to bootstrap the compiler and for
comparison. `nawa` never falls back to it silently. Features added after the switch exist only in
the new one: `let`/`auto`/`mut`/`immut`, `by reference`, optional semicolons, attributes and
warnings, rectangular arrays, ownership and borrowing, pointers and FFI.

## Environment variables

| Variable | Effect |
| --- | --- |
| `NAWA_FRONT` | Path of `nawa-front` |
| `NAWA_LIBRARY` | Folder of the `Nawa` library (default: `lib/Nawa` next to `nawa`) |
| `NAWA_LEGACY_FRONT=1` | Use the legacy front end (ignored when `NAWA_FRONT` is set) |
| `NAWA_WARNINGS=1` or `error` | Same as `--warnings` / `--warnings-as-errors` |
| `NAWA_CLANG` | The `clang` to use for native builds |
| `NAWA_CHECK_MEMORY=1` | Same as `--check-memory`, read at build time (also by `nawac`) |
| `NAWA_HOME` | Where `nawac` looks for what `nawa setup` wrote |
| `NAWA_MAX_MEMORY` | Memory limit of a running program, in bytes (default 4 GiB) |
| `NAWA_TIMINGS=1` | Print module load times |

For testing the implementation: `NAWA_GC_STRESS=1` (a built program collects before every
allocation), `NAWA_GC_STATS=1` (a built program reports collections).

`.cargo/config.toml` sets `NAWA_LEGACY_FRONT=1` for `cargo run` and `cargo test`, so that a freshly
built `nawa` without a `nawa-front` can run.

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Success |
| 1 | Compile error, runtime error, broken contract, uncaught exception, or a failed test |
| 2 | Wrong usage |
| other | What the program passed to `Env.exit(code)` |

Code 101 means the compiler itself crashed; please report it.

## Platforms

Linux x86-64 and Windows x86-64 are built and tested in CI. Commands are the same; executables end in
`.exe` on Windows. Other platforms are not tested.
