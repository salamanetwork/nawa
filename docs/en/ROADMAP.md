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
- Arrays: `Array with depth N of T` is nested; `Array of T[rows, columns]` is rectangular (row-major). They are two different types.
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
the Rust compiler; a null slice is told apart from an empty one; `--link` works in `nawa build` and `nawac`; the VM
and REPL refuse systems code saying `use 'nawa build'`. Target data layout exists for x86-64 only (the address
width in `Llvm.nw` instructions moves in step 6.1). Fields of classes holding a pointer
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
   missing measurements, license, documentation. Accepted.
5. **Design only, not approved for implementation:** [reborrowing](REBORROWING-RFC.md),
   [contracts on borrowing functions](CONTRACTS-RFC.md).

**Ownership series, Phase 6, memory integration and validation: done and accepted** (30 December
2026). It tests how the existing memory models work together and adds no features. It is functional
acceptance within the documented scope, not a proof of memory safety.

Checkpoints (the tags could not be published from the working session, so the commits are recorded
here):

| Checkpoint | Commit |
| --- | --- |
| `phase-5-checkpoint` | `f644eefcdce81a4fc0a70718c39c1e0ab8a43ca3` |
| `ownership-memory-integration-checkpoint` | `a3c8eaaafe802c439224dc0b4aa270d3d4f0cec9` |

**Two tracks.** The ownership series and the main roadmap both number their steps. A step is named by
its track and title: "Ownership: Memory Integration" is not "Main roadmap: Independence", which has
not started. Old numbers stay as they are.

## Source readability and multiline validation

A separate, narrow milestone: long lines in any construct, with the existing syntax. See the
[style guide](NAWA-STYLE-GUIDE.md) and the [formatter specification](FORMATTER-SPEC.md).

## Source infrastructure and precise diagnostics: done, functionally accepted

Accepted by independent review on 31 December 2026, with the review closure below (checkpoints
`c4b41ef` and `bec0ecb`).

Ranges for tokens and expressions, provenance, precise reports and a faithful REPL; no new language
features. See [Source locations](SOURCE-LOCATIONS.md). Not included: columns in NIR, type-name spans, a
machine-readable report format.

**Review closure** (done): validated limits of places, `SourceMap` boundaries, a way to type `:cancel` as
text. Later: a more compact position table, and an RFC on debug information in NIR (version 5 until then).

## Documentation comments and metadata (NDCM): done

`///` and `/** */`, attachment rules, tags and a versioned JSON extraction command
([comments](DOCUMENTATION-COMMENTS.md), [metadata](DOCUMENTATION-METADATA.md)). Source level only: no runtime
reflection, NIR unchanged (5). Awaits the independent review.

## NUCA (long term, registered only)

[The unified computing architecture](NUCA-ROADMAP.md): concurrency, parallelism and beyond, in gated steps.
## Private declarations: done

`private` at the top of a file, checked by the front end written in NAWA ([rules](VISIBILITY.md)). Awaits the
independent review. Package visibility is deferred.

## Read-only views: done

`ReadOnlyArray`, `ReadOnlyMap` and `ReadOnlySet` in `Nawa.ReadOnly` ([views](READ-ONLY.md)). Awaits the
independent review. Deep immutability is not started.

## Callbacks: foundation done

Function values and generic callbacks were audited and four defects fixed: [Callbacks](CALLBACKS.md).
Open design points: [proposal](CALLBACK-CONTRACTS-RFC.md), not approved.

## C and C++ interoperation (ordered, registered only)

1. [Native callbacks, synchronous](FFI-CALLBACKS-RFC.md): done. Retained ones wait for a design.
2. Retained callbacks and their life cycle.
3. Records by value.
4. C variadic functions.
5. Loading shared libraries at run time.
6. Resolving and renaming symbols.
7. Platform-dependent C types.
8. C++ through C ABI wrappers only; no C++ ABI is claimed.
9. Errors a library can recover from.
10. Runtime teardown and physical unloading.
11. Freestanding builds.

Each needs its own design and approval. Cross-thread callbacks wait for NUCA.

## Later phases

- **FFI and freestanding:** C imports, linking, strings, foreign slices and buffers lent to C exist
  ([RFC](FFI-RFC.md), [ABI](FFI-ABI.md), [plan](FFI-PLAN.md)); **Phase 1 is accepted and closed** (checkpoint `f5f0471`, last
  production code `965971b`). Phase 2, exports and libraries for C, is [implemented](EXPORTS-RFC.md) and
  **conditionally accepted** (checkpoint `84bc7db`, NIR 5) with an experimental ABI, not production-ready;
  the review's closure corrections (header names, C++ host, packaged distribution) follow that checkpoint. Missing: callbacks, structs by value, run-time loading, freestanding.
- **Recoverable library errors and runtime teardown** (future, not started): recovery from supported
  errors, unwinding with cleanup, errors returned across the C ABI, freeing the runtime, and a clear line
  between recoverable and unrecoverable failures.
- **Standard library:** today Core, IO, Math, File, Text, Decimal, Set, Types, Memory, Result,
  Process, Path, Directory, Env, Time, Random, Json, Event, Tasks. Missing: collections, numerics,
  networking, HTTP, security, data, system.
- **Independence:** 6.1 back-end interface, 6.2 x86-64 back end, 6.3 object writers (ELF and PE/COFF), 6.4
  moving the runtime and GC to NAWA gradually, 6.5 own linker (a separate project that blocks nothing before
  it). See [Back end](BACKEND.md).
- **Ecosystem:** package manager, LSP, formatter, linter, debugger, then web, scientific computing,
  AI, MCP, embedded and IoT.

## Targeted libraries

Beside the existing ones: Collections, Numerics (vectors, matrices, tensors, statistics, then sparse), Encoding,
Xml, Csv, Compression, Net (TCP, UDP, DNS), Http, Security (with audited implementations), Data, System, Test,
Concurrent, Logging, Diagnostics, Embedded. Existing libraries are not renamed or duplicated. The first applied
project is the **NAWA Network & Automation Toolkit**, from NetAudit.

## Known compatibility issues

- A raw U+000D inside a string literal is removed by the front end written in NAWA and kept by the
  legacy front end, so the string differs. A difference of meaning, not of display. To be decided on
  its own; not changed as part of other work.

## Documentation still missing

A formal language specification, the rest of the ABI specification ([first part](FFI-ABI.md)), runtime and GC internals, a full standard
library reference with every signature, ADRs and a written compatibility policy. The license changes
only by the owner's decision.

## Incremental compilation (D-009, approved, next priority)

Starts after the current assignment: [the RFC](INCREMENTAL-RFC.md).

## NFAT (approved, not started)

Foreign ABI types and interoperability, milestones NFAT-0 to NFAT-5: [the RFC](NFAT-RFC.md). Design and audit
now; implementation after the validation gate. The internal ABI classifier is the NMBA milestone `NMBA-ABI`.
