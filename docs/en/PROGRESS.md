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
| M8 integration | Not started | |

## Left open in 6.6

- Contracts on lambdas and ownership-aware non-escaping callbacks: design only, not written yet.
- A generic function as a value taken from the expected type.
- Method references to methods added by `extend` and to built-in types.

## To check a checkpoint

`cargo test --release --no-fail-fast` with `NAWA_CHECK_BUILD=1` and `NAWA_REQUIRE_CLANG=1`, then
`python3 tools/check_docs.py <nawa> --native`. The PDF books are rebuilt at the end of the work;
until then they are older than the Markdown.
