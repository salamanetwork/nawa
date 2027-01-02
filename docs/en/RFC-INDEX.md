# Design documents (RFCs and decisions)

[English](RFC-INDEX.md) | [العربية](../ar/RFC-INDEX.md)

## Statuses

Proposed, Approved, Experimental, Implemented, Partially implemented, Deferred, Superseded, Rejected.
An approved requirement is not removed silently; a replaced document is marked Superseded and points
to its successor.

## Template for a new proposal

Title, Status, Motivation, Syntax, Semantics, Alternatives, Compatibility, Safety, Implementation,
Testing, Limitations, Open questions, Commits.

## Documents

| Document | Status | Implementation commits |
| --- | --- | --- |
| [Ownership and borrowing](OWNERSHIP.md) | Partially implemented (phases 3 to 6, accepted) | 90decfd, 1ac52f2, 95d2583, 296cefa, da5f1a2, c10aabf |
| [Reborrowing](REBORROWING-RFC.md) | Proposed, not approved | none |
| [Contracts on functions with buffers](CONTRACTS-RFC.md) | Proposed, not approved | none |
| [Runtime linking exception](RUNTIME-EXCEPTION-RFC.md) | Proposed, not adopted | none |
| [First proposal on both](OWNERSHIP-NEXT.md) | Superseded | none |
| [FFI Phase 1](FFI-RFC.md), [C ABI](FFI-ABI.md), [plan](FFI-PLAN.md) | Accepted and closed | `tests/native` |
| [FFI Phase 2: exports](EXPORTS-RFC.md), [plan](EXPORTS-PLAN.md) | Implemented (experimental), pending independent review | `tests/library.rs` |
| [Arrays](ARRAYS.md) | Partially implemented | 4e469d6 |
| [Variables](VARIABLE-SYSTEM.md) | Implemented | git history |
| [Parameters](PARAMETER-SYSTEM.md) | Implemented (`take`/`borrow` under Ownership) | git history |
| [Attributes and warnings](ATTRIBUTES.md) | Partially implemented | git history |
| [Optional semicolons](OPTIONAL-SEMICOLONS.md) | Implemented | git history |
| [Formatter](FORMATTER-SPEC.md) | Proposed | none |
| [Function extensions](FUNCTION-EXTENSIONS.md) | Experimental | git history |
| [NAWA Systems](SYSTEMS.md) | Implemented (x86-64 native) | git history |
| [Memory model](MEMORY-MODEL.md) | Implemented (reference) | |
| [Native representation](NATIVE-REPRESENTATION.md) | Implemented; ownership diagnostics Approved | git history |
| [NIR](NIR.md) | Implemented | git history |
| [NIR module](NIR-MODULE.md) | Implemented | git history |
| [REPL design](REPL-DESIGN.md) | Implemented | git history |
| [Source locations](SOURCE-LOCATIONS-RFC.md) | Implemented (columns at run time not included) | e24fc35, 38a6ce7 |
| [Back end](BACKEND.md) | Approved, not started | |
| [Encapsulation](ENCAPSULATION-RFC.md) | Option A implemented: [Private declarations](VISIBILITY.md) | |
| [Construction kept to a module](CONSTRUCTOR-VISIBILITY-RFC.md) | Approved and implemented | `tests/newfront/moduleonly.nw` |
| [Immutability](IMMUTABILITY-RFC.md) | Option A implemented: [Read-only views](READ-ONLY.md) | |
| [NUCA roadmap](NUCA-ROADMAP.md) | Proposed (registered only) | |
| [Semantics](SEMANTICS.md) | Binding reference | |
| [Function values: open design points](CALLBACK-CONTRACTS-RFC.md) | Proposed, not approved | none |
| [FFI Phase 3: native callbacks](FFI-CALLBACKS-RFC.md) | Approved; synchronous callbacks implemented | `tests/foreign_callbacks.rs` |
| [One generic type system](GENERICS-RFC.md) | Approved; partly implemented (see its table) | `tests/newfront/generics.nw` |
| [Generics that need the types of expressions](GENERICS-INFERENCE-RFC.md) | Implemented, final acceptance waits for review of the measurements | `b3ef8e8` and earlier |
| [Operators of a program's types](OPERATORS-RFC.md) | Approved and implemented | `tests/newfront/operators.nw` |
| [Type extensions](TYPE-EXTENSIONS.md) | Implemented: methods, generic classes, static functions, methods as values | `tests/newfront/extendtypes.nw`, `extensions.nw` |
| [D-007 NFAT: foreign ABI types](NFAT-RFC.md) | Approved, not implemented | fixtures only: `tests/nfat` |
| [D-009 Incremental compilation](INCREMENTAL-RFC.md) | Approved, not started | none |
| [Roadmap](ROADMAP.md) | Approved | |

## Historical records (kept, not maintained)

Older plans, decisions and measurements, in English and Arabic: [the archive](history/README.md).
