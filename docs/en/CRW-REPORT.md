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
| 8 | (found here) `\u{...}` is refused inside `"""` text blocks | Confirmed, not fixed | A compile error, so nothing is silently wrong. Needs a small language decision |
| 9 | `import Nawa.Regex;` is unknown | Expected | Registration is deferred (CRW-7) |

Regression tests: `tests/nullable/` (1-4), a test in `src/heap.rs` (5).

**Limitation:** the legacy front end still cannot lower `assert x == null` or `a ?? b` with a nullable call
("internal error"). It refuses; it does not give a wrong program.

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
