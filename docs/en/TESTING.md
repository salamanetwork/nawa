# Testing and benchmarks

[English](TESTING.md) | [العربية](../ar/TESTING.md)

## Running

```sh
cargo test --release                       # everything; long
cargo test --release --test front          # one group
cargo test --release --test bootstrap      # module bootstrap
python3 tools/check_docs.py target/release/nawa   # documentation
```

| Variable | Effect on tests |
| --- | --- |
| `NAWA_REQUIRE_CLANG=1` | fail instead of skipping when `clang` is missing |
| `NAWA_CHECK_BUILD=1` | every VM test program is also built natively and compared |
| `NAWA_GC_STRESS=1` | a built program collects before every allocation |

## Groups

| Where | What |
| --- | --- |
| unit tests in `src/` | lexer, parser, VM, GC, module reader, owned buffers; documents whose examples are compared |
| `tests/all_features.rs` | every language feature |
| `tests/selfhost.rs` | the front end in NAWA against the Rust one |
| `tests/front.rs` | the default front end: programs, REPL sessions, ownership, borrowing |
| `tests/memory.rs` | managed, owned, borrowed and manual memory together; refused crossings; repeated REPL failures |
| `tests/multiline.rs` | one program on one line and on many: same module and output; broken input; REPL |
| `tests/locations.rs` | exact ranges and notes of reports; lines at run time, VM and native; token ranges and lossless pieces |
| `selfhost/boundaries.nw` | limits of places and of `SourceMap`, built directly (run by `tests/locations.rs`) |
| `tests/module.rs` | module programs give the same output, errors and exit code; damaged modules |
| `tests/bootstrap.rs` | generations are byte-identical |
| `tests/native.rs` | C layout, FFI, memory checks, GC roots |
| `tests/library.rs` | Libraries for C: C hosts, header, shared library, symbols, fatal cases, runtime mismatch |
| `tests/baseline.rs` | a recorded baseline |

**Negative tests:** `tests/newfront/mistakes.txt` holds programs that must be refused, separated by
`---`; the first line of each is the expected message. **Regression:** every fixed defect gets a case.
**Parity:** where both apply, VM and native output, errors and exit code must match.

## CI

| Workflow | On | Does |
| --- | --- | --- |
| `CI` | push, pull request | Linux and Windows with LLVM 23: no warnings (`-D warnings`), documentation links, all tests with `NAWA_CHECK_BUILD`, bootstrap |
| `Dist` | push | builds the distribution and runs it in clean containers |
| `Bench` | see the workflow file | timings and memory |

## Benchmarks

Programs are in `bench/`; `tools/bench.py` measures medians, start-up and memory;
`bench/newfront/{arrays,owned,borrow,ownership}/run.py <nawa>` measure single features.

Record with every number: date, commit, machine, operating system, `clang` version, number of runs and
the range. Do not compare numbers from different machines. An optimized benchmark can remove the work
it measures (inlining, removed allocations), so a small number is not proof that something is free.
Earlier results are kept in the documents of each feature and in the
[NIR module record](../ar/NIR-MODULE-POC.md) (Arabic); measured results are never edited, only added.
