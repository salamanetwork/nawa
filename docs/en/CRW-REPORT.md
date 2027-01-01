# Compiler and runtime work found by Nawa.Regex (CRW)

[English](CRW-REPORT.md) | [العربية](../ar/CRW-REPORT.md)

Writing the Regex library (incubating in `nawa-stdlib`, not part of Core) showed problems in the compiler and
runtime. Each was tried again on the current Core. The library was only read: frozen commit
`b464871a4636d24b565e1d1731e319741a162210`, which was tested against Core `c058b00`. All runs: Linux x86-64,
2 processors.

## Findings

| # | Report | Status | Cause and result |
| --- | --- | --- | --- |
| 1 | Built programs: `a.indexOf(x) ?? a.indexOf(y)` not null when both are | Confirmed, **fixed** | The lowering took a right side that is not a variable or `null` for a value that is surely there. The checker now says whether the result may be null |
| 2 | `"${"` written with `\u` escapes is read as code | Confirmed (VM and built, both front ends), **fixed** | The lexer now keeps an escaped `$` away from the `{` |
| 3 | `assert x == null;` does not build | Confirmed on VM and built, **fixed** | `assert` lowered its two sides without the rules of `==` |
| 4 | (found here) Built: `assert 0 == x` **passes** when `x` is null | Confirmed, **fixed** | Same cause as 3 |
| 5 | VM time grows faster than the number of matches | Confirmed for `replaceAll`, **fixed** | The garbage collector: see below |
| 6 | 25,000 objects 0.15 s, 100,000 objects 3.6 s | **Cannot reproduce** with simple programs, at `c058b00` or now (27-202 ms for 100,000) | The program that gave these numbers was not recorded; probably finding 5 |
| 7 | No private or nested types | **Architectural limitation** | [Proposal](ENCAPSULATION-RFC.md) |
| 8 | (found here) `\u{...}` is refused inside `"""` text blocks | Confirmed, **fixed** after the review approved it | Both front ends decode it in a text block; `tests/nullable/blocks.nw` |
| 9 | `import Nawa.Regex;` is unknown | Expected | Registration is deferred (CRW-7) |

Regression tests: `tests/nullable/` (1-4), a test in `src/heap.rs` (5).

**Closure of findings 1 to 4 in the legacy front end.** This report first said the legacy front end only
*refused* `a ?? b` with a nullable call on the right. That was wrong: it built such a program and printed a
wrong value. It is fixed, as is `assert x == null`, and `tests/nullable/matrix.nw` now gives the same output
from both front ends, on the VM and built.

**Found by the memory measurements, fixed:** at `Memory.limit`, a collection made while a *new* array or map
was growing could free that very collection ("internal error: dead object" in a built program). It is pinned
now; `tests/gc_pressure.nw` covers it.

## VM garbage collection

A collection started when the number of objects doubled. Marking costs as much as everything that is kept,
so a few big arrays (few objects, much to mark) were marked again and again. A collection now also waits
until the memory held grew by half of what was last marked.

| Program (VM) | Before | After |
| --- | ---: | ---: |
| `replaceAll`, 100,000 matches | 26.3 s | 9.0 s |
| `replaceAll`, 50,000 matches | 8.8 s | 4.3 s |
| 1,000,000 integers kept, 2,000,000 small arrays made | 25.4 s, 20 MB peak | 0.68 s, 42 MB peak |
| 300,000 objects kept, 20,000 temporary arrays | 1.30 s, 189 MB | 1.28 s, 189 MB |

The price is that more garbage may wait: peak memory can be higher by about the size of what was last
marked. Built programs already counted bytes and are unchanged.

### Peak memory, before and after

VM, best of 7 for time; "collections", "reclaimed" and "peak held" from an instrumented build.

| Pattern | Time before / after | Peak RSS before / after | Collections | Note |
| --- | --- | --- | --- | --- |
| big arrays kept | 26.9 s / 0.75 s | 20 / 42 MB | 32,258 / 9 | peak held 17 to 35-54 MB |
| short-lived objects | 0.80 / 0.80 s | 19 / 19 MB | 47,619 | unchanged |
| closures | 0.34 / 0.34 s | 19 / 19 MB | 615 | unchanged |
| cycles | 0.84 / 0.79 s | 19.6 / 19.6 MB | 3,999 | 127 MB reclaimed |
| error paths | 0.34 / 0.34 s | 19 / 19 MB | 9,677 | unchanged |
| maps | 0.22 / 0.22 s | 19.5 / 19.5 MB | 46 / 30 | |
| objects kept | 0.66 / 0.66 s | 68 / 72 MB | 19 / 18 | peak held 56 to 58 MB |
| repeated phases | 0.91 / 0.89 s | 35 / 35 MB | 45 / 36 | peak held 28 to 29 MB |
| task roots | 0.38 / 0.20 s | 21.6 / 24 MB | 769 / 44 | peak held 14 to 20 MB |

- **`Memory.limit` works the same before and after.** Passing it forces a collection whatever the threshold: a
  program holding a million integers under a limit 2 MB above what it used kept running; real growth past the
  limit then ends it with `memory limit exceeded`, which cannot be caught.
- **`Memory.collect()`** took 4.7 MB held down to 2.6 MB, the same before and after; the table of object slots
  keeps its size.

## Contracts

3,000,000 calls of a one-line method:

| Contract | VM | Built |
| --- | ---: | ---: |
| none | 1.23 s | 12 ms |
| `requires` | 1.34 s | 11 ms |
| `ensures` with `old(...)` | 1.45 s | 14 ms |
| class `invariant` | 1.92 s | 36 ms |

An `invariant` costs most (about 230 ns a call on the VM), because it is checked around every public method.
Nothing was changed: removing or moving a check would change what a program does. Contracts were never
switched off to measure.

## The library as a workload

`tools/test_regex.py` of the library: 64 programs pass on the VM and built, and 34 contract violations stop
as they should. The library is compiled as a local module; this is **not** a test of an official import.

| `benchmark.nw`, ms | VM `c058b00` | VM now | Built `c058b00` | Built now |
| --- | ---: | ---: | ---: | ---: |
| compile an e-mail pattern x200 | 4639 | 4298 | 262 | 288 |
| count 100,000 words | 2518 | 2398 | 57 | 62 |
| replaceAll 50,000 matches | 11520 | 4380 | 394 | 361 |
| split 100,000 fields | 5209 | 5359 | 113 | 120 |
| Arabic words, 210,000 characters | 1873 | 1560 | 35 | 37 |
| catastrophic pattern to `maxSteps` | 17476 | 16459 | 469 | 485 |

Single runs; differences under about 10% are noise. No claim is made about Perl or PCRE2 speed or
compatibility, and the library is not declared ready for production.

## Still slow

After the fix the VM's own instruction loop is where the time goes. Improving it is a separate design.
