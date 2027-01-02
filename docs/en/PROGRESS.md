# Progress record: unified capabilities assignment (January 2027)

[English](PROGRESS.md) | [العربية](../ar/PROGRESS.md)

Where the work stands, so that it can be resumed from here. It is updated with each milestone.

- Starting checkpoint: `1e29c2fada78ad5d90d7eea1d7553b9d7162e388` (258 tests passed, CI green).
- Branch: `dev-2027`. `main` is not moved until the whole suite and CI are green on the work.

| milestone | state | checkpoint |
| --- | --- | --- |
| M0 issue matrix of the 25 findings | Done | `4cb933b` |
| M1 `--module-path`, build identity, Stdlib handoff | Done. No release published | `4cb933b` |
| M2 FFI Phase 3 | Done. CI passed on Linux and Windows | `1181897` |
| M2 callbacks in the language (6.6) | Method references, unwritten return types, `function throws` | `335a22a` and the commit after it |
| M3 numbers and compiler corrections | Done. CI passed on Linux and Windows | `01f9d43`, `5a12721` |
| M4 unified generics | First part done (see GENERICS-RFC.md) | `a7f9da8` |
| M5 encapsulation and collections | Safe access and `module function` done; the rest open | |
| M6 module and type extensions | Type extensions of Int, Bool, classes, records (TYPE-EXTENSIONS.md); module extensions and static members open | |
| M7 operator overloading | Done: arithmetic, unary minus, ordering (OPERATORS-RFC.md) | |
| M8 integration | Stdlib incubation checked, books rebuilt; performance report open | `68f44a4` |

## The interim review and continuation order

| item | state | checkpoint |
| --- | --- | --- |
| Gate on the reviewed checkpoint | Done: 260 tests passed, none failed; CI, Dist, Bench green; Stdlib incubation 522 examples passed | `032c4eb` |
| Generic methods: types written or read off the values | Done (Option C and the request loop); compile time and memory not measured yet | `07668ba` |
| Constraints (also of classes and records), several, `Iterable`, `Stringifiable` | Done | `f5e8145` |
| `with` accessors; constructor without `as Self` | Done | `dec332b` |
| Several constructors, each extra one starting with `self(...)` | Done | `237553a` |
| `super(...)` picks any constructor of the parent; further constructors initialize the same object | Done | this change |
| `with protected get` and `with private get`; a private accessor stays private in a `protected` section | Done | this change |
| The same for generic classes; `new Box(5)` reads the type off the values; circles refused | Done | this change |
| Imports (IMPORTS.md) | Done: selective imports hide the rest; `public import` re-exports | `4090861`, this change |
| Extension activation | Done: own file and direct imports; `public import` passes no `extend` | `45696d2`, `3e7c78f` |
| `extend module`: constants and functions of a standard module | Done | `15f2671` |
| `+=` and the like with the operators of a class | Done | `d00a3aa` |
| Generic and static extensions, extension method references | Done (TYPE-EXTENSIONS.md); a program can no longer replace a library method | this change |
| Collections, remaining operators, callbacks, RFCs (NACS, NMBA), measurements, final report | Open | |
| Structural equality (decision A), `Memory.same`, unary plus (decision B) | Done (EQUALITY.md); audit: no comparison in the test programs changed its answer | `df8d87c` |
| `Float` as a `Map` key and `Set` item | Done; whole suite run, then the one outdated mistake case replaced and its tests rerun | `c5a5449` |
| RFC D-007 NFAT: audit, design, C/C++/Rust fixtures | Proposed, waits for approval; fixtures compiled on Linux only | `82649ad` |

Measured on the same machine (2 cores), building the sources of `032c4eb` with the front end of
`032c4eb` and with that of `d00a3aa`: `selfhost/module.nw` 45 to 48 s and 44 s, 404 MB at the most;
`examples/everything.nw` 2.5 s and 2.7 s, 103 MB. The front end grew from 11.86 to 12.11 MB. CI
jobs on `a1582a3` took 93 and 104 minutes, longer than before; the cause has not been looked into.
Inference rounds and specialization counts are not measured yet.

Deliberate differences from the front end in Rust: it refuses `as` on a standard module, reads no
new syntax, and refuses a typed call without `of` that this front end now reads from the values.

## Left open in 6.6

- Contracts on lambdas and ownership-aware non-escaping callbacks: design only, not written yet.
- A generic function as a value taken from the expected type.
- Method references to methods added by `extend` and to built-in types.

## To check a checkpoint

`cargo test --release --no-fail-fast` with `NAWA_CHECK_BUILD=1` and `NAWA_REQUIRE_CLANG=1`, then
`python3 tools/check_docs.py <nawa> --native`. The PDF books are rebuilt with
`python3 docs/ar/build-pdf.py`.

## The Stdlib incubation check

`stdlib/incubation` (`b464871`) was run read-only with its own `tools/test.py`, on the VM and built,
through `--module-path`: all 522 examples and the module tests passed. One check of that tool fails:
it expects the old front end to name `Nawa.Statistics` as a module it cannot compile, but a module
that is not registered as official is simply unknown to it.

## Next

1. M5: constructor overloading, structural equality, `Float` keys, more read-only views.
2. M4: explicit types for generic methods, `Box of U` inside a generic method, several constraints,
   `Iterable`, `Stringifiable`, `Numeric`, cost of specialization.
3. M6: module extensions and module constants, static members, extensions of generic classes.
4. M7 and M8: operator benchmarks and performance before and after.
