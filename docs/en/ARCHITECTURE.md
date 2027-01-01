# Compiler and runtime architecture

[English](ARCHITECTURE.md) | [العربية](../ar/ARCHITECTURE.md)

## Two compilers

| | Front end in NAWA (`selfhost/`) | Front end in Rust (`src/`) |
| --- | --- | --- |
| Role | the reference; all new features | Stage 0: builds the first `nawa-front`, and comparison |
| Used | by default | only with `--legacy-front` |

The VM, the native runtime and the module reader are Rust, without external crates.

## Source to execution on the VM

```mermaid
flowchart LR
    subgraph front["front end written in Nawa"]
        direction TB
        S[".nw files"] --> L["Loader"] --> P["Lexer / Parser<br>AST"] --> F["passes and checker"] --> N["NIR"]
    end
    subgraph run["run time in Rust"]
        direction TB
        M["module (text)"] --> R["read, check"] --> B["bytecode"] --> V["VM + GC"]
    end
    front --> run
```

## Source to a native program

```mermaid
flowchart LR
    N["NIR"] --> I["Llvm.nw<br>LLVM IR"] --> C["clang"] --> E["executable"]
    RT["runtime/ (Rust static library<br>embedded in nawa)"] --> C
```

## The passes, in their real order

`selfhost/Loader.nw` (`link`):

| # | Pass | File | Does |
| --- | --- | --- | --- |
| 1 | load and parse | `Loader`, `Lexer`, `Parser`, `Ast` | files and library into one tree; every expression gets an identity (`ExprId`) |
| 2 | macros | `Expand` | expands macros hygienically |
| 3 | extensions | `Extends` | `extend function` |
| 4 | bindings | `Bindings` | `let`/`auto`/`mut`, definite assignment, warnings |
| 5 | type names | `Namespaces` | imported namespaces |
| 6 | ownership | `Owned` | ownership and borrow rules; rewrites to ordinary code with `defer` |
| 7 | grids | `Grids` | rectangular array types |
| 8 | generics | `Generics` | one copy per set of types |
| 9 | grid sizes | `Grids` | completes rectangular declarations |
| 10 | native pointers | `Pointers` | pointer and slice classes |
| 11 | desugar | `Desugar` | simplifies the remaining constructs |
| 12 | check | `Checker`, `Body`, `Classes`, `Rules`, `Types` | names and types |
| 13 | lower | `Lower`, `Nir` | NIR |
| 14 | output | `ModuleWriter` or `Llvm` | module or LLVM IR |

Name resolution and type checking happen in step 12. The ownership pass runs **before** it, so it
resolves owners and calls by itself; keeping the two in agreement is a known risk that the phase 5
audit covers.

## Component boundaries

| Boundary | What crosses it |
| --- | --- |
| Front end → VM | the [module](NIR-MODULE.md), checked again by Rust |
| Front end → native | LLVM IR text; calls into `nawa_rt_*` |
| Program → GC | roots: VM registers, or the native shadow stack |
| Program → owned buffers | natives into `src/owned.rs`, outside the GC |
| Program → C | `external function`, inside `unsafe` |

## Ownership analysis

```mermaid
flowchart TD
    A["AST"] --> B["walk declarations and statements"]
    B --> C{"owner moved, borrowed<br>or out of scope?"}
    C -->|breaks a rule| D["compile error"]
    C -->|ok| E["insert defer release, rewrite move and indexing"]
    E --> F["type checker"]
```

## Memory at run time

```mermaid
flowchart TD
    V["program"] --> H["GC heap: objects, arrays, strings"]
    V --> O["owned buffers<br>released by inserted code"]
    V --> U["manual blocks (unsafe, native)<br>freed by the program"]
    H --> G["collector traces from roots"]
```

See [Memory model](MEMORY-MODEL.md). Tasks are green threads on one operating-system thread.

## Bootstrapping

```mermaid
flowchart LR
    R["nawa --legacy-front<br>(Rust, Stage 0)"] -->|builds selfhost/module.nw| F["nawa-front"]
    F -->|compiles itself| M1["module, generation 1"] -->|compiles itself| M2["generation 2 = generation 1"]
```

Because Stage 0 builds it, code in `selfhost/` uses only what the legacy front end accepts. `build.nw`
and `nawac.nw` are the same compiler producing native programs.

## Other parts

- **Diagnostics:** `src/diagnostics.rs`, shared by the VM and the runtime so errors look the same.
- **REPL:** [design](REPL-DESIGN.md). **Test runner:** `nawa test`, one fresh state per block.
- **Documentation metadata:** `selfhost/DocComments.nw` over `Lexer.keep()` and `Parser.note()`; not part
  of compilation ([format](DOCUMENTATION-METADATA.md)).
- **Distribution:** `tools/dist.py` ([Getting started](GETTING-STARTED.md)).
- **Back ends:** [Back end](BACKEND.md). **Semantics both must share:** [Semantics](SEMANTICS.md).

## Libraries for C

`selfhost/Export.nw` checks `@export` and writes the header; `Pointers.nw` makes one NAWA adapter per export
(scalars and addresses in, the same out); `Llvm.nw` writes the C wrapper, `<lib>_init` and `<lib>_shutdown`
in place of `main`; `runtime/library.rs` holds the state, the owner thread and the stack bounds; `build.rs`
names the runtime so that a mismatched link fails. `src/llvm/link.rs` and `selfhost/nawac.nw` call Clang.

## The FFI library

`lib/Nawa/FFI.nw` is NAWA code; `runtime/ffi.rs` does only what needs raw bytes. `selfhost/Pointers.nw`
writes the `ForeignSlice` records, and `selfhost/Owned.nw` turns an allowed `view.pointer()` into the
address of the buffer and refuses every other use.
