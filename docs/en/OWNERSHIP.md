# Ownership and borrowing

[English](OWNERSHIP.md) | [العربية](../ar/OWNERSHIP.md)

**Status (30 December 2026):** `OwnedBuffer`, `move`, `take`, automatic release, `View`,
`MutableView`, `borrow` and the borrow checker are **implemented** on the VM and native, in the NAWA
front end, and so are moves along the paths of a program and giving an owner a new buffer (phase 5).
The semantics and syntax are approved by the language owner. The restrictions below are
**temporary**.

## Four memory models

| Model | Types |
| --- | --- |
| Garbage collected (default) | `Array`, `String`, objects, `Map` |
| Manual (`unsafe`, native only) | `Pointer`, `RawPointer`, `Slice` |
| Ownership | `OwnedBuffer` |
| Borrowed | `View`, `MutableView` |

No implicit conversion between them.

## Owning

```nawa
import Nawa.IO;
import Nawa.Types.*;

function createBuffer() as OwnedBuffer of Int32
    var data = owned Buffer of Int32(1024);   // all zeros
    return move data;
end

function consume(take data as OwnedBuffer of Int32)
    echo! data.length;
end                                          // released here

function main()
    var buffer = createBuffer();
    buffer[0] = 7;
    var other = move buffer;                  // 'buffer' is invalid from here
    consume(move other);
    echo! Memory.owned();                     // 0
end
```

- Element types: `Byte`, `Int8`, `Short`, `Word`, `Int32`, `UnsignedInteger32`, `Int`,
  `UnsignedInteger64`, `Float32`, `Float`, `Bool`, `Char`.
- `b[i]`, `b[i] = v`, `+=` and the like, `b.length`, `b.elementSize`, `b.dataByteSize`.
- Size 0 is valid. A negative size, overflow, running out of memory or passing `Memory.limit` is a
  fatal error with the line. Every index is checked.
- `Memory.owned()` counts unreleased buffers (a diagnostic). One counter for the **whole process**,
  including all tasks, REPL inputs and tests of one `nawa test` run.
- `owned`, `move` and `take` are contextual words.

## Release

After every owner a `defer` releases it, so it happens on every exit: end of block, `return`,
`break`, `continue`, `throw`. Release and your own `defer`s run in reverse order of declaration, so a
`defer` written after the resource sees it alive. A moved value releases nothing. The value of
`return` is computed first.

A fatal error runs no `defer`: a program ends and the operating system takes the memory. `nawa test`
and the REPL continue, so the VM releases every buffer made during the failed execution that is still
alive.

## Keeping ownership from getting lost

- A call that returns a buffer is accepted in two places only: the value of a new variable, or
  `return` in a function returning `OwnedBuffer`. Not as an argument, a collection element, `spawn`,
  or returned as `Any`.
- `return` inside a lambda belongs to the lambda.
- An owner is its declaration, not its name: every new declaration hides earlier ones with the same
  name in its scope only.

## Moves along paths

An owner may be moved inside `if`, `match`, a loop or `try`. The compiler follows every path and
refuses a use where the buffer may be gone:

| Where paths meet | The owner is | Using or moving it |
| --- | --- | --- |
| no path moved it | live | allowed |
| every path moved it | moved | error: `'b' was moved and cannot be used` |
| some paths moved it | maybe moved | error: `'b' may have been moved on the way here` |

- A path that ends in `return`, `throw`, `break` or `continue` does not reach the code after it.
- A loop: a buffer from outside must be there again when the next turn starts. Move it only before a
  `break` or `return`, or give the owner a new buffer before the turn ends.
- A `catch` can be reached from any statement of the `try`, so whatever the `try` moved may be gone.
- A `match` statement without `else` counts "no case matched" as one more path.

**Release needs no flag.** `move` empties the old owner, and releasing an empty owner does nothing,
so each buffer is released exactly once on every path.

The analysis runs on the structured syntax tree (NAWA has no `goto`), in one pass: a loop whose end
could differ from its start is refused rather than iterated.

## Giving an owner a new buffer

`b = owned Buffer of T(n);`, `b = move c;` or `b = make();`, with the same element type. The new
buffer is made first: if that fails, `b` keeps the one it has. Then the old one is released. It is
refused for `const`, `let` and `immut`, while `b` is borrowed, for a view, inside `defer`, for
`b = move b`, and with `+=` and the like.

```nawa
import Nawa.IO;
import Nawa.Types.*;

function consume(take data as OwnedBuffer of Int32)
    echo! data.length;
end

function main()
    var buffer = owned Buffer of Int32(4);
    for i in 0..<3 do
        consume(move buffer);
        buffer = owned Buffer of Int32(i + 1);    // the next turn finds a buffer again
    end
    if buffer.length > 2 then
        consume(move buffer);
    end
    buffer = owned Buffer of Int32(8);            // valid again, moved or not
    echo! buffer.length;
end
```

## Temporarily refused

What the compiler cannot prove is a compile error.

| Refused | Planned to open with |
| --- | --- |
| `move` of an owner used by a `defer` | later |
| `defer` in a function that returns a buffer | later |
| `requires` / `ensures` on a function with buffers | later (design needed) |
| In a call with `move`: any other argument than a literal or variable name | later |
| A call with `move` inside a larger expression | later |
| In a call with `move`: leaving a parameter to a default that is not a literal | later |
| Buffers as parameters or results of methods, interfaces or lambdas, or in a field, `Array`, `Any` or generic (a local variable inside a method is allowed) | later |
| An owner in a closure or `spawn`, printing it or copying it | not allowed in this version |
| A `native record` element | after its rules are fixed |
| `owned` at the top level of a REPL input (inside a function it works) | later |

Ownership moves at the moment `move x` is evaluated. Because the other arguments are literals or
names, no catchable error can occur between the move and the function receiving it.

## Borrowing

```nawa fragment
borrow buffer as view            // View of Int32: read only, several allowed
    echo! view[0];
end

borrow mut buffer as view        // MutableView of Int32: exclusive
    view[0] = 100;
end

function inspect(borrow data as View of Int32)
    echo! data[0];
end
function process(borrow mut data as MutableView of Int32)
    data[0] = 100;
end

inspect(borrow buffer);
process(borrow mut buffer);
```

- A view gives `v[i]`, `v.length`, `v.elementSize`, `v.dataByteSize`; `v[i] = x` and `+=` for a
  `MutableView` only.
- The borrow ends with the block or the call, however it is left (`return`, `break`, `continue`, an
  error). Borrows are **lexical**.
- It does not own, release or copy: the view is the same buffer under another name, so making it
  allocates nothing and does not depend on the size.
- `View` and `MutableView` come only from an `OwnedBuffer`.

| While borrowed by | Read owner | Write owner | another `borrow` | `borrow mut` | `move` |
| --- | --- | --- | --- | --- | --- |
| `borrow` | yes | no | yes | no | no |
| `borrow mut` | no (not even `length`) | no | no | no | no |

**Binding and content:** `let` and `immut` forbid assigning the variable again; they say nothing about
changing the buffer's content. The kind of borrow decides that, so `borrow mut` of a `let` owner is
allowed.

**Refused:** a view in a variable, field, collection or `Any`; returning, copying, printing or
`for x in` a view; capturing it in a closure; `spawn` of a borrowing function; borrowing a view
(no reborrowing: a function with a view parameter cannot pass it on or recurse with it); `borrow`
parameters in methods, interfaces and lambdas; `requires`/`ensures` on a borrowing function.

## How it is implemented

- `selfhost/Owned.nw`: a pass before the type checker. It checks the rules on the AST, writes a small
  class per element type, adds `defer x.release();` and turns `move x` into `x.take()`. For each owner
  it tracks the element type, the number of read borrows, a write borrow and whether it is live, moved
  or maybe moved on the path being walked.
- `src/owned.rs`: the block itself, outside the GC, with the same checks on the VM and native.
- VM: the handle is a number in a table and is checked. Native: the block's address.
- One small GC object per creation or move. Indexing allocates nothing.
- The NIR module format did not change.

## Performance (baseline)

`python3 bench/newfront/owned/run.py <nawa>`, Linux x86-64, 2 CPUs, median of 5.

| Program | Time |
| --- | --- |
| 20 rounds of write and read on a million `Int32`: `Array` | 0.19 s |
| same with a manual `Slice` | 0.12 s |
| same with `OwnedBuffer` | 0.35 s |
| 100 thousand allocations and releases of 256 elements: `Array` | 0.19 s |
| same with `OwnedBuffer` | 0.02 s |

Indexing is slower because each access calls a runtime function that is not inlined; emitting load and
store directly in LLVM is the planned improvement.

`python3 bench/newfront/borrow/run.py <nawa>`: 20 rounds on a million `Int32` through a view 0.29 s,
directly through the owner 0.36 s (range 0.28 to 0.36, so within noise). 10 million borrows passed to
a parameter: 0.04 s for a buffer of one element and of a million, no GC collections. clang inlines
this call, so the number shows the cost does not depend on size, not the price of a call.

## Holder-based destruction

Each creation or move makes a small **holder** object that carries the handle of one buffer. The
buffer lives outside the GC; the holder is an ordinary GC object. They have separate lifetimes: a
moved-from holder stays until the collector takes it, and the collector never releases a buffer.
There are no drop flags. The invariants, and what keeps each:

| Invariant | Kept by |
| --- | --- |
| A live buffer has exactly one owner | the compile-time pass |
| A transfer invalidates the former holder | `take` empties it |
| Releasing an empty holder is safe | handle 0 releases nothing |
| Nothing is released twice | the above; the handle table reports it in checked mode |
| A failed transfer or reassignment cannot lose the buffer | the new buffer is made before the old one is released |
| No release or move while borrowed | refused at compile time; reported in checked mode |
| A live owner or view is not invalidated by the GC | the buffer is not GC memory; holders in use are roots |
| Cleanup is deterministic on every exit that runs deferred code | release is deferred code |

## Macros

A macro is expanded **before** ownership is checked (then generics and types), so the rules apply to
the copied code. Every variable a macro declares is renamed, including the view of a `borrow` block,
so an argument cannot be captured by it. An argument written twice is evaluated twice:
`two!(owned Buffer of Int32(2))` makes two buffers, and moving through a repeated argument is refused.
A macro cannot create a function value, `return`, leave a loop of the caller, or use a `match` case
that binds names. Internal names used by the compiler cannot be written in a program.

## What the path analysis accepts and refuses

| Program | Result |
| --- | --- |
| move an outer owner and give it a new buffer in the same turn of a loop | accepted |
| a moved owner gets a new buffer in every turn and is moved again | accepted |
| move, then `break` or `return` | accepted |
| move in an inner block of a new owner with the same name | accepted: another owner |
| `b = source()` that throws, then use `b` in `catch` | accepted: `b` keeps its buffer |
| move, then `continue`, without a new buffer | refused |
| move in an inner loop followed by `break`, inside an outer loop | refused: the outer loop loses it |
| use after a move on one path of `if` or `match`, also nested | refused |
| use in `catch` of an owner the `try` moved, even after the line that fails | refused |
| use after a move in unreachable code | refused |

A conservative case: an owner that was moved **before** a loop and gets a new buffer only inside it is
still treated as moved after the loop, unless it is given a buffer again there.

## Cleanup after failures

| Failure | `catch` | What is released |
| --- | --- | --- |
| Thrown error | yes | every owner of the frames left, with your `defer`s |
| Contract failure, index or arithmetic error, memory limit, deadlock | no | no deferred code. A program ends; in `nawa test` and the REPL the VM releases the buffers of the failed run |
| Memory-safety report of checked mode | no | the same |
| Internal runtime failure | no | the same |

## Run-time diagnostics

`nawa build --check-memory` (or `NAWA_CHECK_MEMORY=1`, also for running on the VM) checks while the
program runs what the compiler has proved. It is a net under the compiler: a correct compiler never
lets these happen.

| Reported | How |
| --- | --- |
| Invalid or old handle, use after release (also through a view) | slot and generation; the line of the release when still known |
| Double release | same table |
| Release while borrowed, move while borrowed, conflicting borrows | a borrow count in the block, kept by code added in this mode only |
| A borrow that ends without having begun | the same count |
| Buffers never released | counted when the program ends well |

The VM always checks handles; it counts borrows only in this mode. A normal build has none of this
code. It is separate from the checks of manual (`unsafe`) memory.

`tests/faults.rs` compiles programs that break the rules with a front end whose static rules are
removed (only inside the test) and checks the report, line and exit code on the VM and native.

**Not detected:** which name made an access (a view is the same object as its owner, so using an
owner while it is lent for writing is found by the compiler only), and a borrow that never ends on a
buffer that is also never released. Unbalanced counts are covered by unit tests only, as no source
program produces them. These checks are not a proof of memory safety.

## Cost of phase 5

`python3 bench/newfront/ownership/run.py <nawa> 3`, Linux x86-64, 2 CPUs, clang 18, median of 3
(30 December 2026).

| Program | VM | Native | Native, checked |
| --- | --- | --- | --- |
| `straight`: 10 million buffers, released by their owner | 10.26 s | 0.89 s | 5.15 s |
| `branches`: the same, half of them moved on a branch | 16.35 s | 1.84 s | 9.76 s |
| `reassign`: 10 million new buffers for one owner | 10.29 s | 1.12 s | 5.01 s |
| `access`: 40 million checked accesses through borrows | 13.35 s | 0.38 s | 0.91 s |

| Program | Buffers allocated | Holders allocated (of them by a move) | GC collections, native | Peak memory |
| --- | --- | --- | --- | --- |
| `straight` | 10,000,000 | 10,000,002 (0) | 38 | 16 MB |
| `branches` | 10,000,000 | 15,000,002 (5,000,000) | 57 | 16 MB |
| `reassign` | 10,000,001 | 10,000,003 (0) | 38 | 16 MB |
| `access` | 1 | 3 (0) | 0 | 16 MB |

Buffer counts follow from the programs; holder counts are measured (`NAWA_GC_STATS=2`). The VM peaks
at 21 MB.

**Normal builds, before and after the diagnostics** (compiler at `fed279e` against this one, same
machine and programs): 0.99 / 0.89 s, 1.84 / 1.84 s, 1.14 / 1.12 s, 0.36 / 0.38 s. The differences are
within the spread of the runs, holder counts and collections are identical, and the normal LLVM IR has
no diagnostic call (`tests/faults.rs`).

**Cost of `--check-memory`** (the earlier compiler did not check owned buffers): 2.4 times for accesses,
4.5 to 5.8 times for programs that only create and release buffers, where each operation takes a lock
and looks up the table.

- Cleanup: a create-and-release of a small buffer is about 0.09 microseconds in `straight`, holder and
  collection included. A move adds about 0.2 microseconds in `branches`, with the call it is passed to.
  The release alone was not isolated.
- Compile time: 0.17 to 0.30 s per file, checked or not; no measurable difference.
- Every access, `release` and `take` is a call that clang does not inline into the runtime. Its share
  was not measured by itself; the baseline above (`Array` 0.19 s, `OwnedBuffer` 0.35 s) is the nearest
  comparison.
- There are no drop flags. Holders are accepted for now; avoiding them is a later optimization.

## Planned next

Performance, correctness first: moving without an allocation, fewer holder objects, typed loads and
stores emitted directly in LLVM, fewer runtime calls, better use of ownership in optimization, and a
cheaper checked mode.

Diagnostics:

- the identity of the access path, so that using a suspended or lending name is seen at run time;
- finding a borrow that was abandoned and never ends;
- an end-to-end test of unbalanced borrow counters.

Reborrowing and non-lexical lifetimes are not approved for implementation.

## Lending a buffer to C

`view.pointer()` gives the address of the items for one call of an `external` function:

```
external function fill(data as Pointer of Byte, count as Int);

function main()
    var buffer = owned Buffer of Byte(16);
    borrow mut buffer as view
        unsafe
            fill(view.pointer(), view.length);
        end
    end
end
```

Only a `MutableView`, only as a direct argument, only inside `unsafe`. The owner stays borrowed, so it
cannot be moved, released or replaced during the call; the arguments are worked out inside the borrow. A
function that returns a pointer cannot be given it, and neither can a task. The same view may be given
twice in one call, so the C function must allow overlap. See [Systems](SYSTEMS.md#8-lending-an-ownedbuffer-to-c).
