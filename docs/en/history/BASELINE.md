# Baseline: the point to return to

> **Archived record.** Translated from the Arabic original on 30 December 2026. It is not current
> documentation; see [the archive index](README.md).

| Item | Value |
|---|---|
| Tag | `v0.5.0` (commit `845d7e7`) |
| CI on the tag | passed on Windows and Linux |
| Local Rust | rustc 1.100.1 (20ddd0171 2026-11-25) |
| Local clang | Ubuntu clang 18.1.3 |

CI used LLVM 23; the local machine LLVM 18.

```text
git checkout v0.5.0
cargo build --release
cargo test --release          # needs clang for the native tests
nawa setup                    # once
nawa build selfhost/nawac.nw -o nawac
```

`v0.5.0` has a known crash: deep recursion inside `spawn` with large functions. Fixed afterwards.

| Test kind | Where |
|---|---|
| hand-written behaviour (stdout, error message), VM and native | `tests/baseline/` |
| language and VM | `src/*.rs`, `tests/all_features/` |
| LLVM native | `src/llvm/tests.rs` |
| compile errors | `tests/mistakes.txt` |
| comparing compilers and bootstrap | `tests/selfhost.rs` |

The limits known then are in section 5 of the [AI hand-off](../../ar/AI-HANDOFF.md) and
[chapter 4](../../ar/4-usage-future.md) (Arabic).
