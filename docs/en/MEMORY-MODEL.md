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

## Compatibility matrix

**Safe**: supported in safe code. **Unsafe**: supported only inside `unsafe`; correctness is the
author's responsibility. **Rejected**: a compile error. **Unsupported**: no way exists. **Planned**:
designed or intended, not implemented.

| From and to | Status | Notes |
| --- | --- | --- |
| Managed objects alive beside owners and views | Safe | the collector cannot move or free a buffer |
| Owned or borrowed buffer stored in a field, `Array`, tuple, enum, `Any`, interpolation or closure | Rejected | |
| Owned buffer of managed values (`String`, objects) | Rejected | |
| `borrow` of a managed value | Rejected | only owned buffers are lent |
| Owned to borrowed | Safe | `borrow`, `borrow mut` |
| Borrowed to owned, or a view borrowed again | Rejected | reborrowing: Planned |
| Items copied between a buffer or view and a `Slice` | Unsafe | values are copied; no address of the buffer is given |
| Address or slice of an owned buffer | Rejected | |
| Native record items in owned buffers | Planned | |
| `Pointer`, `Slice` kept in a record, `Array`, closure | Safe to keep, Unsafe to use | nothing tracks the block's lifetime |
| Managed reference inside manual memory or a `native record` | Rejected | the collector does not look there |
| Address of a managed object | Unsupported | there is no pinning |
| Conversion between `Array`, `Slice`, `Pointer`, `RawPointer`, `Int` by assignment | Rejected | `raw()` and `Memory.cast` are explicit |
| `external` with numbers, `Bool`, pointers, `RawPointer` | Unsafe | native only |
| `external` with `String`, `Array`, `Slice`, buffers or views | Rejected | pass `pointer()` and `length` of a slice |
| Functions exported to C | Implemented (experimental) | [ownership rules](EXPORTS-RFC.md#4-memory-and-ownership) |
| Callbacks from C, structs by value | Unsupported | |
| Owned buffer or view given to a task | Rejected | each task may make its own |
| `Pointer` or `Slice` given to a task | Allowed | freeing before the task has used it is undefined |

Manual and foreign memory exist in built programs only. The refused rows are kept in
`tests/memory/refused.txt`, `tests/newfront/mistakes.txt` and `tests/native/`.

## Failed runs that share a process

A REPL input waits for the tasks it starts; if they cannot finish, it fails with a deadlock and they
end. After a failed input or `test` block the VM releases the buffers made during it. Manual memory
and C do not exist on the VM.

A task cannot throw to its waiter: `spawn` of a function that `throws` is refused, also inside `try`.
Spawn a function that catches the error itself and returns what happened.
Catch inside the task.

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
| Use after free | not found (undefined) | found while the block is held (last 16 MB) |
| Reading outside a block | not found (undefined) | found if outside every block, not inside another |
| Leaks | no | report at exit |

A use after free is reported, also inside a task, while the freed block is still held: the last 16 MB
of freed blocks. After more was freed, or when the address was given out again, it is **not** found.
The check looks at addresses, not at which pointer is used. `--check-memory` is a help for finding
errors and is not a proof of memory safety.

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

## Memory that C owns

It is reached through a `ForeignSlice of T` ([Systems](SYSTEMS.md#7-memory-that-c-owns)), a type of its own,
never through a list of trusted addresses. Ordinary pointers are checked as strictly as before. Its bounds
are what the program said; its lifetime is not checked.

**Guaranteed**, in ordinary and in `--check-memory` builds:

- A foreign range is refused when it touches a block of `Memory.allocate` or the storage of an owned buffer:
  from inside, over the start, or covering it. The storage is whole words, so the padding after the last
  item is protected too.
- A range of no elements is refused when it **starts** inside such memory, its first byte included, also for
  a block of no elements. One past the end of a block is outside it.
- `f.pointer()` and `f.at(i)` look at the address again, so an address that NAWA has taken since the slice
  was made is refused. This is what keeps `Memory.free(f.pointer())` from freeing a NAWA block.
- `--check-memory` adds the freed blocks it still holds (the last 16 MB) to the refused memory, and looks
  again at every access through a foreign slice.

**Not guaranteed:**

- A pointer does not remember that it came from a foreign slice. Arithmetic on it (`offset`, `Memory.cast`)
  can reach NAWA memory; in an ordinary build nothing stops that.
- A range that was accepted is not watched in an ordinary build: if C frees it and NAWA is given the same
  address, `f[i]` reads NAWA memory. A freed address that NAWA no longer holds is not recognized.

**Logical and physical size.** `Memory.used` and `Memory.limit` count what the program asked for: items
times their size, for `Memory.allocate` and for owned buffers, the same on the VM and in a built program.
Padding to a whole word, the tables of the checker and the blocks held by `--check-memory` are not counted,
so the process uses more than `Memory.used` says. Bounds of a buffer go by its item count.
