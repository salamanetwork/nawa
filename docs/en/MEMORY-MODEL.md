# Memory model

[English](MEMORY-MODEL.md) | [العربية](../ar/MEMORY-MODEL.md)

## Four models

| Model | Status | Purpose |
| --- | --- | --- |
| Managed (default, GC) | implemented | ease of programming |
| Ownership | `OwnedBuffer`: [Ownership](OWNERSHIP.md) | safety and deterministic release |
| Borrowed | `View`, `MutableView` of an `OwnedBuffer`, checked at compile time | access without copying or owning |
| Manual / unsafe | implemented, native only: [Systems](SYSTEMS.md) | full control |

There is no implicit conversion between them.

## Guarantees and assumptions

- **Guaranteed by the language (in safe code):** no dangling reference to managed objects; bounds and
  overflow checks; owned buffers are released once on normal and exceptional exits; a borrowed buffer
  is not moved, released or written through its owner while the borrow forbids it.
- **Assumed by the implementation:** the ownership pass of the compiler is correct. In a native
  program the release and borrow guarantees rest on that compile-time analysis: a defect in it could
  become a use-after-free. The VM additionally checks buffer handles at run time.
- **`unsafe` and `external` are the trust boundary.** Nothing inside them is guaranteed.
- There is no formal proof of any of these.

## Managed and native are separate

- The GC does not see memory from `Memory.allocate`, and it holds no managed references (no `String`,
  no classes).
- The address of a managed object is never given to outside code: there is no pinning.
- Pointers and slices are values (numbers), not GC references.

## What needs unsafe

Reading and writing memory, `allocate`, `free`, `copy`, `fill`, `cast`, and calling an
`external function`.

Safe without it: `offset`, `at`, slicing, `pointer` and `raw` compute an address and do not touch it.
`at` and slicing are bounds-checked. `offset` is **not**: it can produce a pointer outside the block,
and reading it inside `unsafe` is your responsibility. Its arithmetic is checked for overflow and
never produces address 0.

Safe code cannot make an address up: there is no `new` for a pointer or slice, and `address` and
`length` are read-only.

## Errors and what finds them

| Error | Without checking | With `--check-memory` |
| --- | --- | --- |
| Index or slicing out of bounds | always found | found |
| Null from C or memory where not allowed | always found | found |
| `Memory.cast` with wrong alignment | always found | found |
| `free` of an address that does not start a live block | found | found |
| Double free | **may be missed** if the address was reused | found while the block is held (last 16 MB) |
| Use after free | not found (undefined) | same limit |
| Reading outside a block | not found (undefined) | found if outside every block, not inside another |
| Leaks | no | report at exit |

## Identity, lifetime and provenance of pointers

- **Identity:** a pointer is only an address. An old pointer and a new one at the same address are
  equal.
- **Stale pointers:** after `free`, every copy of the pointer and every slice made from it keeps its
  value and bounds; the data is gone. Using it is undefined.
- **Lifetime:** valid from `allocate` to `free`. A pointer does not keep its block alive.
- **Provenance:** a correct pointer is derived from a block (`pointer`, `at`, slicing, `offset` inside
  it) or comes from C for live memory. A pointer moved out of its block into another is a program
  error even if not detected.
- Computing an address is not undefined: it is checked integer arithmetic, turned into a pointer only
  at access (no `getelementptr inbounds` on user memory).

## Undefined behaviour (inside unsafe only)

- Access through a stale pointer or outside its block.
- Misaligned access through an address from C (only `Memory.cast` checks alignment).
- An `external` signature that does not match the C function, or a wrong address from it.
- C or another thread writing the same memory at the same time.

## Cleanup and fatal errors

- Memory from C is freed by C; memory from `Memory.allocate` is not passed to C's `free`.
- Manual memory is not freed automatically: use `defer`.
- A fatal error ends the process without running `defer`; the operating system takes the memory back.

## Limits of the checker

It does not see memory allocated, freed or written by C, and an old freed block may be reused. **No
reported error does not prove a program safe.**
