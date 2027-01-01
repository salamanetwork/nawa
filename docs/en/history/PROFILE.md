# Profiling the Nawa compiler

> **Archived record.** Translated from the Arabic original on 30 December 2026. It is not current
> documentation; see [the archive index](README.md).

Linux, 2 CPUs, best of 5; `.nw` to LLVM IR, without `clang` or running.

| Program | Rust | Nawa (native) | Ratio | Peak memory (Rust / Nawa) |
|---|---|---|---|---|
| `hello` | 0.004s | 0.023s | 6x | 13 / 13 MB |
| `tests/all_features` | 0.105s | 3.2s | 30x | 13 / 31 MB |
| the compiler (`selfhost/build.nw`) | 0.41s | 9.0s | 22x | 75 / 201 MB |

| Phase (ms) | Rust, all_features | Nawa, all_features | Nawa, compiler |
|---|---|---|---|
| load | 8 | 151 | 1966 |
| prepare (generics, types) | 63 | 2167 | 1294 |
| lower (NIR) | 9 | 92 | 1482 |
| llvm | 20 | 324 | 3985 |

(Phase times come from an instrumented build and do not add up exactly to the first table.)

## Causes
1. In `all_features` the checker stopped at each new generic call or `spawn`, made the instance and
   checked the **whole program** again: 29 times, about 58 ms each in Nawa against 2 ms in Rust.
2. Runtime (callgrind, overlapping shares): `Map` set about 23% (SipHash), string joining 17%, GC 18%,
   value comparison 10%.
3. About 13% zeroing memory: large functions zero hundreds of GC root slots per call. An inference from
   the IR, not certainly the only source.
4. The compiler itself differs: checked once; time goes into writing IR as text and reading.

## Runtime experiments (in a separate copy, not applied)

| Experiment | all_features | compiler | Cost |
|---|---|---|---|
| unchanged | 3.31s | 8.64s | |
| faster `Map` hasher | 2.46s | 8.62s | opens key-collision attacks on programs reading untrusted input |
| GC starts at 16 MB | 2.44s | 8.88s | more memory (31 to 44 MB) |
| both | 2.34s | 9.03s | both |

## Options

| # | Fix | Expected gain (estimate) | Risk |
| --- | --- | --- | --- |
| 1 | the checker collects all instance requests at once | `all_features` from 3.2 s to about 1.2 s | medium: in both compilers, and the first error message may change |
| 2 | a faster hasher **with a random seed** | under 25% | low if the seed is applied correctly |
| 3 | fewer root slots in generated code | not known yet | medium: a mistake breaks the GC |
| 4 | write the IR with `StringBuilder` instead of joining strings | for the compiler itself, not known yet | low |

## Targets proposed (decided by the owner)

- Small programs under 0.05 s (met: 0.023 s).
- `all_features` under 0.5 s before the Nawa compiler becomes the primary one, which needs fix 1 and other
  improvements.

## Second batch: results

Tool: `python tools/bench.py <nawa>`, on Linux and Windows in CI (workflow `Bench`); the numbers are
**medians**.

**The checker no longer redoes what passed** (applied, `3524193`): a function, class or test that passed
without asking for an instance is not checked again, and calls are rewritten only in what is redone. Order,
instance names, messages and IR are unchanged, and the Rust compiler was not changed. The declaration tables
are still rebuilt every round (about 70 ms on `all_features`).

| `all_features`, Nawa compiler | Before | After | Target 0.5 s |
|---|---|---|---|
| CI Linux (4 cores) | 1.64s | 0.44s | met |
| CI Windows (4 cores) | 1.86s | 0.78s | no |
| development machine (2 cores) | 2.55s | 0.95s | no |

Peak memory unchanged (31 MB Linux, 38 MB Windows). The compiler itself did not gain, being checked once
already; differences between CI runs (5.7 and 4.6 s on Linux, 6.8 and 7.6 s on Windows) are noise between CI
machines (locally 8.39 s before, 8.47 s after). Start-up of `hello` unchanged (VM 0.002 s Linux, 0.009 s
Windows; native 0.001 s and 0.008 s).

**IR text building** (studied, not applied): 8.33 s unchanged, 8.75 s with three `add` calls per line,
8.01 s with an `Array`, 8.16 s with both: within noise.

**Hashing** (study only): SipHash against an Fx hasher: `all_features` 0.90 / 0.80 s, compiler 8.36 /
8.21 s, NetAudit 0.100 / 0.099 s. **Recommendation: keep SipHash**: `Map` reads untrusted input, a seed
does not protect Fx from collisions that ignore it, and the gain is small. Map order comes from
insertion, so the hasher does not affect compiler output.

GC roots and defaults were not touched.
