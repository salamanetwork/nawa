# Approved roadmap

[English](ROADMAP.md) | [العربية](../ar/ROADMAP.md)

Source: the language owner's decision (Ahmed Salama), 29 December 2026.
Principle: **Simple by Design. Safe by Default. Powerful by Choice. Built to Evolve.**

## Fixed decisions

- A general-purpose language. Web, AI, MCP, embedded and similar areas arrive as libraries, not as
  core keywords.
- The compiler written in NAWA is the reference. The Rust compiler is Stage 0 and a comparison tool,
  used only when asked for.
- `?` after `Pointer`, `Slice` and `RawPointer` belongs to the outer type.
- Memory: Managed (default), then Owned/Borrowed, then Manual/Unsafe.
- Arrays: `Array with depth N of T` is nested; `Array of T[rows, columns]` is rectangular.
- Independence from Rust, LLVM and clang is a gradual official goal. LLVM stays an optional back end.

**Needs the owner's decision:** changing the license, a breaking change, changing agreed syntax,
replacing the memory model, a mandatory external dependency, changing safety guarantees, removing a
component without a replacement, or a large architectural decision not covered here.

**Each work group:** implementation, tests (with bootstrap when needed), CI on Windows and Linux,
measurement when performance is affected, documentation in both languages, its own commit, a short
report.

## Systems foundation: done

`Pointer`, `RawPointer`, `Slice`, `unsafe` and manual memory; `native record` with C layout,
`--check-memory` and `external function`; unboxed representation and GC rooting; no silent fallback to
the Rust compiler. Target data layout exists for x86-64 only. Fields of classes holding a pointer
still box it.

## Current batches

| Batch | Contents | Status |
| --- | --- | --- |
| Arrays | rectangular, compact storage, measurement, metadata and API | mostly done: [Arrays](ARRAYS.md) |
| Variables | [Variables](VARIABLE-SYSTEM.md) | **implemented** |
| Ownership and parameters | [Ownership](OWNERSHIP.md), [Parameters](PARAMETER-SYSTEM.md) | **implemented**: parameters, owned buffers, lexical borrowing |
| Ease of use | [Semicolons](OPTIONAL-SEMICOLONS.md), [Attributes](ATTRIBUTES.md), [Extensions](FUNCTION-EXTENSIONS.md) | implemented; extensions experimental |

## Ownership: in progress

1. **Done:** owned buffers and `move`; `View`, `MutableView` and the lexical borrow checker;
   functionally accepted by independent review.
2. **Phase 5, done:** safety audit, ownership analysis along the paths of a program, reassignment.
3. **Phase 5, done:** ownership diagnostics under `--check-memory` and benchmarks.
4. **Phase 5.6, done (review closure):** macro audit, more path tests, end-to-end diagnostic tests,
   missing measurements, license, documentation. **Stopped here for review; Phase 6 is not started.**
5. **Design only, not approved for implementation:** [reborrowing](REBORROWING-RFC.md),
   [contracts on borrowing functions](CONTRACTS-RFC.md).

**Checkpoint `phase-5-checkpoint`:** commit `f644eef` (CI and Dist passed; Bench passed on `b37af30`,
the last code change).

**Phase 6 of the ownership series: memory integration and validation** (authorized 30 December 2026).
It tests how the existing memory models work together and adds no features. It is not the
"Independence" work listed below, which has not started.

## Later phases

- **FFI and freestanding:** C imports and linking exist. Missing: C strings and buffers, export,
  object files, callbacks, structs by value, freestanding.
- **Standard library:** today Core, IO, Math, File, Text, Decimal, Set, Types, Memory, Result,
  Process, Path, Directory, Env, Time, Random, Json, Event, Tasks. Missing: collections, numerics,
  networking, HTTP, security, data, system.
- **Independence:** back-end interface, x86-64 back end, ELF and PE/COFF writers, moving the runtime
  and GC to NAWA, own linker ([Back end](BACKEND.md)).
- **Ecosystem:** package manager, LSP, formatter, linter, debugger, then web, scientific computing,
  AI, MCP, embedded and IoT.

## Documentation still missing

A formal language specification, an ABI/FFI specification, runtime and GC internals, a full standard
library reference with every signature, ADRs and a written compatibility policy. The license changes
only by the owner's decision.
