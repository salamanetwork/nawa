# NAWA documentation

[English](INDEX.md) | [العربية](../ar/INDEX.md)

English is the canonical version; every page has a complete Arabic companion.

## Getting started

- [Getting started](GETTING-STARTED.md): install, build, distribute, troubleshoot
- [Command line](CLI.md)

## The language

- [Guide](GUIDE.md): a tour by example
- [Reference](REFERENCE.md): the rules
- [Semantics](SEMANTICS.md): behaviour both back ends share
- [Documentation comments](DOCUMENTATION-COMMENTS.md) · [Documentation metadata](DOCUMENTATION-METADATA.md)
- [Source locations and diagnostics](SOURCE-LOCATIONS.md) · [Tooling integration](TOOLING-INTEGRATION.md)
- [Standard library](STDLIB.md)
- [Generics and constructors](GENERICS-AND-CONSTRUCTORS.md) · [Equality](EQUALITY.md) · [Incremental compilation (D-009)](INCREMENTAL-RFC.md) · [Imports](IMPORTS.md) · [Experimental modules (`--module-path`)](MODULE-PATH.md) · [Stdlib handoff](STDLIB-HANDOFF.md) ·
  [Issue matrix](STDLIB-ISSUES.md) · [Progress record](PROGRESS.md)
- [Arrays](ARRAYS.md) · [Variables](VARIABLE-SYSTEM.md) · [Parameters](PARAMETER-SYSTEM.md) ·
  [Attributes](ATTRIBUTES.md) · [Semicolons](OPTIONAL-SEMICOLONS.md) ·
  [Function extensions](FUNCTION-EXTENSIONS.md)

## Memory and systems

- [Memory model](MEMORY-MODEL.md)
- [Ownership and borrowing](OWNERSHIP.md)
- [Reborrowing (proposal)](REBORROWING-RFC.md)
- [Contracts on functions with buffers (proposal)](CONTRACTS-RFC.md)
- [NAWA Systems](SYSTEMS.md): pointers, slices, `unsafe`, FFI
- [Native representation](NATIVE-REPRESENTATION.md)
- [FFI Phase 1](FFI-RFC.md) · [C ABI](FFI-ABI.md) · [FFI plan](FFI-PLAN.md)
- [Libraries for C: exports](EXPORTS-RFC.md) · [plan](EXPORTS-PLAN.md) · [example](../../examples/clibrary/README.md)

## Inside

- [Architecture](ARCHITECTURE.md)
- [NIR](NIR.md) · [NIR module](NIR-MODULE.md) · [REPL design](REPL-DESIGN.md) ·
  [Back end](BACKEND.md)

## Project

- [Roadmap](ROADMAP.md) · [Design documents](RFC-INDEX.md) · [Testing](TESTING.md) ·
  [Glossary](GLOSSARY.md)
- [Contributing](../../CONTRIBUTING.md) · [Changelog](../../CHANGELOG.md) ·
  [Security](../../SECURITY.md)
- [Archive of historical documents](history/README.md)
- [The book (PDF)](Nawa-book.pdf)
- [NAWA style guide](NAWA-STYLE-GUIDE.md) (long lines; default 125 characters)
- [Formatter specification (proposed)](FORMATTER-SPEC.md)
- [Licensing](LICENSING.md)
- [Documentation and publishing policy](PUBLISHING.md)
- [Compiler and runtime work found by Regex](CRW-REPORT.md)
- [Private declarations](VISIBILITY.md)
- [Read-only views](READ-ONLY.md)
- [Callbacks (function values)](CALLBACKS.md)
- [NACS: advanced contracts (proposed)](NACS-RFC.md)
- [FFI Phase 3: native callbacks](FFI-CALLBACKS-RFC.md)
- [One generic type system](GENERICS-RFC.md)
- [Generics that need the types of expressions](GENERICS-INFERENCE-RFC.md)
- [Operators of your own types](OPERATORS-RFC.md)
- [Type extensions](TYPE-EXTENSIONS.md)
- [Constructor visibility ](CONSTRUCTOR-VISIBILITY-RFC.md)
- [Validation against Regex](REGEX-VALIDATION.md)
- Studies: [encapsulation](ENCAPSULATION-RFC.md) · [immutability](IMMUTABILITY-RFC.md) ·
  [NUCA roadmap](NUCA-ROADMAP.md)
- [Runtime linking exception (proposal)](RUNTIME-EXCEPTION-RFC.md)
