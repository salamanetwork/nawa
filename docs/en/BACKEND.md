# Back-end architecture

[English](BACKEND.md) | [العربية](../ar/BACKEND.md)

## Today

```
source -> lexer/parser -> expand, generics, Pointers, desugar, checker -> Lower -> NIR
NIR -> ModuleWriter -> VM (Rust)
NIR -> Llvm.nw -> LLVM IR -> clang + runtime (Rust) -> executable
```

- The reference front end is written in NAWA in `selfhost/`. NIR is described in [NIR](NIR.md) and
  `selfhost/Nir.nw`.
- The back end receives `Code` (functions) and `Shape` (type descriptions) and does not read the AST.
- Systems features exist in the LLVM path only, on x86-64 Windows and Linux.

## A back-end interface is still missing

There is no explicit interface yet. What `Llvm.nw` relies on, and any other back end would need:

- the representation of each kind (size, whether it is a GC reference, number of field slots);
- GC roots (shadow stack);
- runtime calls (`nawa_rt_*`);
- errors and call traces.

A first piece of the target layer exists: `selfhost/Target.nw` (sizes, alignment, address and `Slice`
types). The address width is still written as `i64` in `Llvm.nw`, and as `Int` in `Pointers.nw`.

## Order of work (see [Roadmap](ROADMAP.md))

| | |
| --- | --- |
| 6.1 | Back-end interface and runtime ABI (roots, calls, errors), with a proof of concept |
| 6.2 | x86-64 back end |
| 6.3 | ELF and PE/COFF object writers, linked with an existing linker |
| 6.4 | Move the runtime, VM and GC to NAWA step by step |
| 6.5 | Own linker, other architectures, debug information |

An own linker is a separate project that does not block 6.2 or 6.4. LLVM stays as an option.

## NMBA: the multi-backend direction

Identifier: NMBA. Status: **Proposed (direction recorded only). No other back end is authorized.**

NMBA is the long-term direction of several back ends behind one front end and NIR. What exists today is the
VM and the LLVM path. A further back end would start from the missing interface listed above (roots, calls,
errors, representation). The internal ABI classifier is the separate milestone `NMBA-ABI` in the
[roadmap](ROADMAP.md).
