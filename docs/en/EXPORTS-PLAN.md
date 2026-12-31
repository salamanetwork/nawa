# FFI Phase 2: implementation and acceptance plan

[English](EXPORTS-PLAN.md) | [العربية](../ar/EXPORTS-PLAN.md)

**Steps 2.0 to 2.5 are done (31 December 2026) and wait for the independent review.** The result and its
limits are in the [reference](EXPORTS-RFC.md).

## 1. Steps

| Step | Content | Files | Done when |
| --- | --- | --- | --- |
| 2.0 | Owner decisions written into the design | documents | approved |
| 2.1 | `@export` parsed and checked; every refusal of section 2 has a message | `selfhost/Parser.nw`, checker, `Pointers.nw` | refusal tests pass on Linux and Windows |
| 2.2 | Library mode: wrappers, `init`, `shutdown`, owner thread, stack bounds | `selfhost/Llvm.nw`, `runtime/lib.rs`, `green.rs` | a C host runs the scalar and pointer tests |
| 2.3 | `--emit-object`, `--emit-header`, `--library-name` | `src/main.rs`, `src/llvm/link.rs`, `selfhost/nawac.nw` | host links object + runtime on both systems |
| 2.4 | Shared libraries with hidden runtime | `link.rs` | symbol list test; DLL and import library |
| 2.5 | Documents, both languages, PDFs; review | documents | accepted |

Each step ends with tests, CI and a review. 2.4 can be approved later.

## 2. Acceptance tests (a C host, Linux and Windows)

| Case | Expected |
| --- | --- |
| executable in C calls an export; header compiles as C and as C++ with warnings as errors | links and runs |
| every ABI type, both directions, limit values, narrow signs | same as C, as for imports |
| pointer and length in and out; `native record` by pointer; NULL where allowed and where not | correct; fatal for NULL into non-null |
| 1,000,000 calls | stable memory, no root left behind |
| `init` twice; export before `init`; after `shutdown`; `init` after `shutdown` | the results of 5.2 |
| export and `init` from a second thread; reentry through a C function | refused or fatal as stated |
| statics and top-level statements | run once, at `init` |
| tasks spawned inside a call | all finished at return |
| deep recursion on a host thread with a small stack | NAWA's message, not a crash |
| caught error turned into a status code; index out of bounds | code returned; process ends with the report |
| GC stress (`NAWA_GC_STRESS=1`) over all of the above | same results |
| `--check-memory`: leak, double free through exports | reported |
| symbols of the object and of the shared library | only exports, `init`, `shutdown` in the shared one |
| `String` or object in a signature; duplicate or reserved symbol; `main` with exports | compile errors |
| programs without exports | same IR and behaviour as before |

## 3. What the tests do not cover

- The acceptance tests are `tests/library.rs`, run on Linux and Windows x86-64 by CI.
- Not tested: several NAWA libraries in one process, `fork`, C++ exceptions through NAWA frames (all
  unsupported), and memory growth over hours.
