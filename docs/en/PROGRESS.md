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
| Collections, operators study, callbacks, RFCs (NACS, NMBA), measurements | Done with the limits below; waits for review | `4596571`, `31601b8` |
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

## Final acceptance gate (2 January 2027)

| check | result |
| --- | --- |
| Clean `cargo test --release --no-fail-fast` with `NAWA_CHECK_BUILD` and clang, `3f8258c` | 260 passed, 0 failed, 0 ignored. Includes the bootstrap checks |
| Stdlib incubation `b464871`, read-only, `--module-path` | 522 of 522 examples ran on the VM and built. Two checks fail, below |
| `selfhost/module.nw`, same machine, 3 runs | `032c4eb`: 58.8 to 66.8 s, 403 MB. `3f8258c`: 55.8 to 58.6 s, 429 MB |
| `examples/everything.nw` | 3.0 to 3.8 s before, 3.1 to 3.3 s after; 103 MB both |
| Front end size | 11.86 MB before, 12.39 MB after |

The two Stdlib checks that fail:

1. `numerical conformance` expects the front end in Rust to name `Nawa.Statistics` as a module it cannot
   compile. An unregistered module is unknown to it. This failed the same way at `032c4eb`.
2. `Random source-only preflight` compiles the incubation `Random.nw` as a program file. It declares
   `Array.shuffle`, which the library has, and a program may no longer replace a library method. Installed as
   the module `Nawa.Random` the same file works, and its examples pass. **Needs a decision.**

### Compatibility changes since `032c4eb`

- A selective import hides the other names of a standard module.
- `extend` never replaces a method of the standard library.
- `Map` has `tryGet`, so a program's own `Map.tryGet` needs another name.
- One generic declaration is copied at most 1000 times.
- Earlier in this series: records and collections compare by content, and unary `+` is accepted.

## Left open after 6.6

- Contracts on lambdas and ownership-aware non-escaping callbacks: a proposal only ([NACS](NACS-RFC.md)).
- `==` of a class, and operators on a type parameter: need a decision ([operators](OPERATORS-RFC.md)).
- A generic function with a constraint, and a generic method, as a value.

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

1. Performance measurements and CI timing.
2. The full release suite on one checkpoint, CI on Linux and Windows, Dist, Bench, the bootstrap check.
3. The frozen Stdlib workloads again, the 25 findings one by one, the PDF books, artifacts and checksums.
4. Then D-009 ([incremental compilation](INCREMENTAL-RFC.md)).
