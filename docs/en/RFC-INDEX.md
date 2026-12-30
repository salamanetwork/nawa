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
| [Ownership and borrowing](OWNERSHIP.md) | Partially implemented (phases 3 to 5; phase 5 awaits review) | 90decfd, 1ac52f2, 95d2583, 296cefa, da5f1a2 |
| [Reborrowing](REBORROWING-RFC.md) | Proposed, not approved | none |
| [Contracts on functions with buffers](CONTRACTS-RFC.md) | Proposed, not approved | none |
| [First proposal on both](OWNERSHIP-NEXT.md) | Superseded | none |
| [Arrays](ARRAYS.md) | Partially implemented | 4e469d6 |
| [Variables](VARIABLE-SYSTEM.md) | Implemented | git history |
| [Parameters](PARAMETER-SYSTEM.md) | Implemented (`take`/`borrow` under Ownership) | git history |
| [Attributes and warnings](ATTRIBUTES.md) | Partially implemented | git history |
| [Optional semicolons](OPTIONAL-SEMICOLONS.md) | Implemented | git history |
| [Function extensions](FUNCTION-EXTENSIONS.md) | Experimental | git history |
| [NAWA Systems](SYSTEMS.md) | Implemented (x86-64 native) | git history |
| [Memory model](MEMORY-MODEL.md) | Implemented (reference) | |
| [Native representation](NATIVE-REPRESENTATION.md) | Implemented; ownership diagnostics Approved | git history |
| [NIR](NIR.md) | Implemented | git history |
| [NIR module](NIR-MODULE.md) | Implemented | git history |
| [REPL design](REPL-DESIGN.md) | Implemented | git history |
| [Back end](BACKEND.md) | Approved, not started | |
| [Semantics](SEMANTICS.md) | Binding reference | |
| [Roadmap](ROADMAP.md) | Approved | |

## Historical records (Arabic only, kept, not maintained)

| Document | What it was | Status today |
| --- | --- | --- |
| [Old roadmap 0.3 to 1.0](../ROADMAP.md) | first plan | Superseded by [Roadmap](ROADMAP.md) |
| [0.4 specification](../spec/0.4.md) | approved 0.4 additions | Implemented; the guide is current |
| [Foundations](../FOUNDATIONS.md) | LLVM and bootstrapping decisions | Implemented |
| [LLVM, milestone 3](../LLVM.md), [milestone 4](../M4.md), [milestone 5](../M5.md) | native build plans | Implemented |
| [NAWA Systems RFC](../ar/RFC-SYSTEMS.md) | approved decision | Implemented; see [Systems](SYSTEMS.md) |
| [Module experiment](../ar/NIR-MODULE-POC.md) | proof of concept and measurements | Superseded by [NIR module](NIR-MODULE.md) |
| [Baseline](../ar/BASELINE.md), [Profiling](../ar/PROFILE.md), [AI hand-off](../ar/AI-HANDOFF.md) | snapshots | Historical |
| [The book, chapters 1 to 6](../ar/README.md) | the project's story | Historical; may describe older behaviour |
