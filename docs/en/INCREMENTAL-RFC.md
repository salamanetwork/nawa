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

## CI duration, investigated

The review asked why CI went from about 57-70 minutes to 93-104. Step times from GitHub, in minutes, as
`cargo test` step / bootstrap step:

| Commit | Linux | Windows |
| --- | --- | --- |
| `c85b5f8` | 65.2 / 3.3 | 95.9 / 4.7 |
| `1cdbe24` | 54.0 / 2.8 | 95.5 / 4.7 |
| `3c647c3` | 74.4 / 4.0 | 69.9 / 3.6 |
| `e4e9bdb` | 66.0 / 3.3 | 54.6 / 3.0 |
| `3e7c78f` | 85.8 / 4.5 | 97.1 / 4.8 |
| `f31f111` | 67.3 / 3.5 | 53.9 / 3.0 |

- The two jobs of one commit differ by up to 1.8 times, and later commits are fast again. A change in the code
  cannot do that.
- The `cargo test` step stays at about 19 to 21 times the bootstrap step in every row, so a slow job is slow
  at everything.

Conclusion: the long runs are most likely slower hosted machines, not a slower compiler. This is an inference
from timings; the hardware of each run was not recorded, and a small growth of the suite could hide inside
the variation. Milestone 1 should record the machine and the time of each test binary.

## Milestones, in order

1. Timing and progress reporting for the compiler's stages and the test stages.
2. Safe reuse of identical test infrastructure artifacts.
3. A sound incremental front end prototype.
4. Conservative selection of affected tests.
5. Incremental native compilation, where the measurements justify it.

## Generic specialization

Registered here by the architectural review of 2 January 2027. Inferring the type arguments of generic
classes costs one pass over the program for each link of a chain, so the time grows with the square of the
chain (see [the measurements](GENERICS-INFERENCE-RFC.md)). The limit of 1000 copies of one declaration is a
temporary safeguard, not the solution. The work:

1. Batch independent specialization requests.
2. Deduplicate requests with stable identities of the declaration and of the instantiation.
3. Introduce worklists that know their dependencies.
4. Check the affected bodies again, not unrelated code.
5. Detect specialization that expands recursively or does not converge.
6. Measure the number of specializations and of checking rounds, the compilation time and the peak memory.

No compiler rewrite is started without approval, and no diagnostic is weakened to improve a measurement.

## Constraints

No test is weakened, skipped or removed to gain time, and compiler correctness is not traded for
speed. A reused or incremental result must be the result a full build would give; that equality is
tested.
