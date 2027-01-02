# D-009: Incremental compilation and developer feedback

[English](INCREMENTAL-RFC.md) | [العربية](../ar/INCREMENTAL-RFC.md)

Status: Approved as the next priority milestone, not started. It begins after the current assignment
is closed.

## What was observed

CI run 53251479922 (commit `c85b5f8`, successful), the `selfhost` test suite:

| Job | Suite time | Share of the `cargo test` time |
| --- | --- | --- |
| Linux | 3148.62 s | about 81-83% |
| Windows | 4800.61 s | about 81-83% |

These are measurements, not a diagnosis. The cause is to be found by profiling. The same suite has
also varied from 38 to 83 minutes between nearly identical commits, so one run is not a baseline.

## Milestones, in order

1. Timing and progress reporting for the compiler's stages and the test stages.
2. Safe reuse of identical test infrastructure artifacts.
3. A sound incremental front end prototype.
4. Conservative selection of affected tests.
5. Incremental native compilation, where the measurements justify it.

## Constraints

No test is weakened, skipped or removed to gain time, and compiler correctness is not traded for
speed. A reused or incremental result must be the result a full build would give; that equality is
tested.
