# Use, productivity and the future

> **Archived:** a historical record that is not updated and may describe old behaviour. Current documents are in the [index](../INDEX.md). English counterpart of [the Arabic original](../../ar/4-usage-future.md).

## Starting on your machine

| Step | Command |
|---|---|
| get the latest code | `git pull` |
| build the compiler | `cargo build --release` |
| run a program | `target/release/nawa program.nw` |
| make a native program | `target/release/nawa build program.nw -o app` |
| build `nawac` | `target/release/nawa build selfhost/nawac.nw -o nawac` |
| set it up (once) | `target/release/nawa setup` |
| use it | `nawac program.nw` |
| fast compile for trying | `nawac --fast program.nw` |

**Needed:** Rust to build `nawa` the first time, and `clang` from LLVM 23.1 for any native program. Running on the VM needs no `clang`.

After a `git pull` that changes the compiler: build `nawa`, then `nawa setup`, then `nawac` again.

## A suggested work cycle

1. Write and try with `nawa file.nw` (immediate).
2. Write `test "..." ... end` and run `nawa test file.nw`.
3. Put `requires` / `ensures` contracts on important functions: a mistake stops where it happens.
4. When done, `nawa build` for the final program.

## Performance

### Program speed: VM against native

Measured on Linux with two CPUs and clang 18 (not 23.1), from `docs/LLVM.md`:

| Program | VM | native |
|---|---|---|
| `fib.nw` | 0.66s | 0.015s |
| `loop.nw` | 12.0s | 0.34s |
| `primes.nw` | 41.1s | 0.51s |
| `float.nw` | 16.2s | 0.11s |

Programs built with `nawac` run at the **same** speed as those built with `nawa build`.

### Compile time (28 December, a two-CPU machine)

| Program | `nawa build` | `nawac` |
|---|---|---|
| the all-features program | 2.6s | 5.5s |
| the compiler itself | 18.9s | 26.8s |

Most of the time is spent in `clang` optimizing.

### `nawac --fast`: faster compile, slower program

`--fast` tells `clang` not to optimize (`-O0`).

| Program | Compile: normal → fast | Run: normal → fast |
|---|---|---|
| the compiler itself | 27.8s → 11.4s | 8.6s → 9.2s |
| the all-features program | 5.4s → 3.3s | — |
| `loop.nw` | — | 0.42s → 0.80s |
| `primes.nw` | — | 0.59s → 1.04s |
| `float.nw` | — | 0.12s → 0.43s |

**Use it while trying things**, and build without it for the final program, especially with heavy computation.

## Limits at that time, plainly

| Limit | Effect |
|---|---|
| no external libraries and no package manager | everything comes from the standard library |
| no networking and no databases | not suited to a server yet |
| no formatter and no editor support (LSP) | writing without help in the editor |
| green threads on one core | no speed-up from several processors |
| `nawac` compiles slower and has no REPL or `test` | `nawa` is the daily tool |
| the runtime is in Rust | NAWA is not yet fully independent |
| the project is very new (days) | not tried with large programs in real use |

## The future: the suggestion, in order

| # | Step | Why |
|---|---|---|
| 1 | **write a real program you need** in your work | the best way to learn what is missing |
| 2 | TCP and networking in the library | useful for networking work |
| 3 | formatter and LSP | comfort in writing |
| 4 | the runtime in NAWA | needs low-level memory access; a large, postponed decision |

The rest of the plan is in `docs/ROADMAP.md` (its ✅ marks are not all up to date).
