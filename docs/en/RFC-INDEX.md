# Design documents (RFCs and decisions)

[English](RFC-INDEX.md) | [العربية](../ar/RFC-INDEX.md)

## Lifecycle

Identifier of this process: RFC-LIFECYCLE.

| Status | Meaning |
| --- | --- |
| Proposed | Written down; not to be implemented |
| Approved | Approved by the owner or reviewer; not implemented yet |
| Partially implemented | Some of the approved or described scope works; the document says which |
| Implemented | Works and has tests; not yet accepted by review |
| Validated and accepted | Implemented, verified and accepted by review |
| Deferred | Put off; needs something else first |
| Superseded or rejected | Kept for history; points to its successor if there is one |

An identifier never changes or gets reused. An approved requirement is not removed silently. "—" under
"Approved" means no date was recorded, not that there was no approval. Dates are recorded from now on.

## Template for a new proposal

Identifier, Title, Status, Depends on, Approval date, Motivation, Syntax, Semantics, Alternatives,
Compatibility, Safety, Implementation, Testing, Limitations, Open questions, Commits.

## Documents

| Identifier | Document | Status | Depends on | Approved | Commits and evidence |
| --- | --- | --- | --- | --- | --- |
| OWN | [Ownership and borrowing (phases 3 to 6)](OWNERSHIP.md) | Validated and accepted | — | — | 90decfd 1ac52f2 95d2583 296cefa da5f1a2 c10aabf |
| REBORROW | [Reborrowing](REBORROWING-RFC.md) | Proposed | OWN | — | — |
| BUF-CONTRACTS | [Contracts on functions with buffers](CONTRACTS-RFC.md) | Proposed | OWN | — | — |
| NACS | [Advanced contract system](NACS-RFC.md) | Proposed | OWN, CALLBACKS | — | — |
| RUNTIME-EXC | [Runtime linking exception](RUNTIME-EXCEPTION-RFC.md) | Proposed | — | — | — |
| OWN-NEXT | [First proposal on ownership](OWNERSHIP-NEXT.md) | Superseded or rejected | — | — | — |
| FFI-1 | [FFI Phase 1](FFI-RFC.md) | Validated and accepted | — | — | `tests/native` |
| FFI-2 | [FFI Phase 2: exports](EXPORTS-RFC.md) | Implemented | FFI-1 | — | `tests/library.rs` |
| FFI-3 | [FFI Phase 3: native callbacks (synchronous)](FFI-CALLBACKS-RFC.md) | Implemented | FFI-1 | — | `tests/foreign_callbacks.rs` |
| CALLBACKS | [Function values](CALLBACKS.md) | Partially implemented | — | — | `tests/callbacks.rs`, `tests/newfront/genericvalues.nw` |
| CALLBACK-OPEN | [Function values: open design points](CALLBACK-CONTRACTS-RFC.md) | Proposed | CALLBACKS | — | — |
| GENERICS | [One generic type system](GENERICS-RFC.md) | Partially implemented | — | — | `tests/newfront/generics.nw` |
| GEN-INFER | [Inference needing expression types](GENERICS-INFERENCE-RFC.md) | Implemented | GENERICS | 2027-01-02 | b3ef8e8 e4e9bdb |
| D-002 | [Property accessors (`with`)](GENERICS-AND-CONSTRUCTORS.md) | Implemented | — | — | dec332b, `tests/newfront/accessors.nw` |
| D-004 | [Constructor system](GENERICS-AND-CONSTRUCTORS.md) | Implemented | GENERICS | 2027-01-02 | 237553a 3c647c3 4596571, `tests/newfront/constructors.nw`, `superctor.nw`, `initorder.nw` |
| CTOR-MODULE | [Construction kept to a module](CONSTRUCTOR-VISIBILITY-RFC.md) | Implemented | D-004 | — | 462c115, `tests/newfront/moduleonly.nw` |
| NUMIS | [Modules and imports](IMPORTS.md) | Implemented | — | 2027-01-02 | 4090861 df1c7fe 3e7c78f 569ee1e, `tests/newfront/imports.nw`, `reexports.nw` |
| NMTES | [Module and type extensions](TYPE-EXTENSIONS.md) | Implemented | NUMIS | 2027-01-02 | 9f06432 f31f111, `tests/newfront/extensions.nw` |
| OPERATORS | [Operators of a program's types](OPERATORS-RFC.md) | Partially implemented | — | — | 5faf64b d00a3aa, `tests/newfront/operators.nw` |
| ENCAPS | [Encapsulation, option A](ENCAPSULATION-RFC.md) | Implemented | — | — | `tests/private.rs` |
| IMMUT | [Read-only views, option A](READ-ONLY.md) | Implemented | — | — | 4596571, `tests/readonly.rs` |
| ARRAYS | [Arrays](ARRAYS.md) | Partially implemented | — | — | 4e469d6 |
| VARS | [Variables](VARIABLE-SYSTEM.md) | Implemented | — | — | git history |
| PARAMS | [Parameters](PARAMETER-SYSTEM.md) | Implemented | OWN | — | git history |
| ATTRS | [Attributes and warnings](ATTRIBUTES.md) | Partially implemented | — | — | git history |
| SEMI | [Optional semicolons](OPTIONAL-SEMICOLONS.md) | Implemented | — | — | `tests/multiline.rs` |
| FORMATTER | [Formatter](FORMATTER-SPEC.md) | Proposed | — | — | — |
| FUNC-EXT | [Function extensions (experimental)](FUNCTION-EXTENSIONS.md) | Implemented | — | — | git history |
| SYSTEMS | [NAWA Systems (x86-64 native)](SYSTEMS.md) | Implemented | — | — | git history |
| MEMORY | [Memory model (reference)](MEMORY-MODEL.md) | Implemented | — | — | — |
| NATIVE-REP | [Native representation](NATIVE-REPRESENTATION.md) | Implemented | — | — | git history |
| NIR | [NIR](NIR.md), [module format](NIR-MODULE.md) | Implemented | — | — | git history |
| REPL | [REPL design](REPL-DESIGN.md) | Implemented | — | — | `tests/repl` |
| LOCATIONS | [Source locations](SOURCE-LOCATIONS-RFC.md) | Partially implemented | — | — | e24fc35 38a6ce7 |
| BACKEND | [Back-end interface](BACKEND.md) | Approved | — | — | — |
| NMBA | [Multi-backend direction](BACKEND.md) | Proposed | BACKEND | — | — |
| NUCA | [NUCA roadmap](NUCA-ROADMAP.md) | Proposed | — | — | — |
| D-007 | [NFAT: foreign ABI types](NFAT-RFC.md) | Approved | FFI-1 | — | fixtures: `tests/nfat` |
| D-009 | [Incremental compilation](INCREMENTAL-RFC.md) | Approved | — | 2027-01-02 | — |
| SEMANTICS | [Semantics (binding reference)](SEMANTICS.md) | Approved | — | — | — |
| ROADMAP | [Roadmap](ROADMAP.md) | Approved | — | — | — |

FFI plans and the C ABI: [ABI](FFI-ABI.md), [Phase 1 plan](FFI-PLAN.md), [exports plan](EXPORTS-PLAN.md).

## Historical records (kept, not maintained)

Older plans, decisions and measurements, in English and Arabic: [the archive](history/README.md).
