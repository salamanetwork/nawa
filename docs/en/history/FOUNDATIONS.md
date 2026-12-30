# Nawa foundations: the compiler and bootstrapping

> **Archived record.** Translated from the Arabic original on 30 December 2026. It is not current
> documentation; see [the archive index](README.md).

Status at the time: **draft for review**; no code had changed because of it.

## 1. Goal
- Nawa is **interpreted** normally and **compiled** when asked (`nawa build`).
- Nawa will write itself (bootstrapping).
- A program gives the **same result** both ways.

## 2. Limits
No external Rust libraries. Old code keeps working. The interpreter needs nothing installed;
`clang` is needed only by `nawa build`.

## 3. State then, and what was missing
`loader → lexer → parser → expand → generics → checker → compiler → vm`

| What existed | Problem for a compiler |
|---|---|
| The checker's notes were keyed by tree node addresses | a back end had to read the tree again and rely on the same notes |
| A VM `Value` carries its type at run time | compiled code needs types at compile time |
| `s[i]` and `s.length` counted characters every time | a lexer written in Nawa would be O(n²) |
| Generic functions could not create generic classes; no generic methods | a compiler written in Nawa needs them |

In our favour: generic classes are expanded into a real class per type, which suits LLVM.

## 4. Proposed design
```
                         ┌─> bytecode ─> VM            (nawa run)
source → checker → NIR ──┤
                         └─> LLVM IR (.ll) ─> clang    (nawa build)
                                              + runtime
```
- **4.1 NIR, a typed intermediate form.** Every value and variable has a written type. Everything
  implicit becomes explicit: `Int` to `Decimal` conversion, range checks, contract checks, error
  paths. Functions of basic blocks and jumps, like LLVM. No back end reads the tree. `nawa ir
  file.nw` prints it.
- **4.2 LLVM IR as text.** Nawa writes a `.ll` file and calls `clang`; no LLVM library is linked.
  Pinned version: LLVM 23.1 (the text form has no compatibility guarantee). Windows also needs
  Visual Studio Build Tools at build time.
- **4.3 Types in compiled code:** `Int`/`UnsignedInteger64` as `i64`; `Byte`, `Short`, `Word`,
  `Int32` as `i8`, `i16`, `i16`, `i32` with the same range checks; `Float`/`Float32` as
  `double`/`float` (arithmetic in `double`); `Bool`/`Char` as `i1`/`i32`; `Decimal` as `i128` with
  its scale; strings, objects and collections as pointers to GC objects; `T?` as a null pointer for
  objects and a value with a flag for numbers; `Any` and `List` as a value with its type.
- **4.4 Errors.** `throw` becomes a returned value with an error flag that the caller checks, no C++
  exceptions. Run-time errors stop the program with the same message and stack lines as the VM.
- **4.5 Runtime and GC.** A runtime library in Rust (no crates), built once and linked with every
  program; the same Rust code serves the VM and the compiler. Mark-and-sweep GC with a **shadow
  stack**.

## 5. Behaviour to be fixed by a specification
1. Arguments are evaluated left to right. 2. `Int` overflow is an error, also compiled. 3. Division
by zero for `Int`, `Float`, `Decimal`. 4. How `Float` prints. 5. Order of `Map` and `Set`. 6. When
`invariant` and `ensures` are checked. 7. `String` counts characters; an "all ASCII" mark inside keeps
access fast.

## 6. Bootstrapping stages

| Stage | Compiler written in | Built by |
|---|---|---|
| stage0 | Rust | cargo |
| stage1 | Nawa | stage0 |
| stage2 | Nawa | stage1 |
| stage3 | Nawa | stage2 |

Success: the `.ll` stage2 produces for the compiler is **identical** to stage3's. At first the runtime
stays in Rust; writing it in Nawa needs low-level memory access, a postponed decision.

## 7. Features needed to write the compiler
Variants and their destructuring in `match`, generic methods, generic functions creating generic
classes, namespaces, binary files, and running an external program (`clang`): numbers 38, 39, 15, 36,
20, 23 and 26 of the [old roadmap](ROADMAP-0.3-to-1.0.md).

## 8. Order of work

| # | Stage | Done when |
|---|---|---|
| M1 | Behaviour specification (section 5) and string performance | every item has a test |
| M2 | NIR, and the VM runs from it | all tests pass, not slower |
| M3 ✅ | `nawa build` for a small part: numbers, conditions, loops, functions | same output both ways |
| M4 ✅ | runtime, GC, strings, classes | GC stress test passes |
| M5 ✅ | the rest of the language | **all** tests run both ways in CI on Windows and Linux |
| M6 ✅ | the features of section 7 (variants became `enum` with data) | |
| M7 | Nawa written in Nawa | stage2 = stage3 |

M1 and M2 come before batch 2, and every later feature must be done in both back ends.

## 9. Decisions then asked of the owner
1. Release 0.4.0 before M1? (recommended: yes, a fixed point to return to)
2. Stop new features until M3? (recommended: yes, else each is written twice)
3. First target systems Windows x64 and Linux x64? (recommended)
