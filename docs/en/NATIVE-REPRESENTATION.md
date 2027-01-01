# Native representation

[English](NATIVE-REPRESENTATION.md) | [العربية](../ar/NATIVE-REPRESENTATION.md)

How NAWA Systems values are represented in a built program (`nawa build`). The VM does not have these
types.

## Sizes on x86-64

| Type | In registers and variables | null |
| --- | --- | --- |
| `Pointer of T`, `RawPointer` | 8 bytes: the address | none |
| `Pointer?`, `RawPointer?` | 8 bytes, same form | address 0 |
| `Slice of T` | 16 bytes: `{data_pointer, length}` | none |
| `Slice? of T` | 16 bytes, same form | `{0, 0}` |

- A valid empty slice has `data_pointer != 0` and `length == 0`; it is not null.
- `data_pointer == 0` with `length > 0` is invalid and no operation produces it.
- A slice's form is **not** a C ABI: pass `s.pointer()` and `s.length`.

## Type identity

In NIR the type stays `obj Pointer of Int32`, not an integer. `Shape.unboxed` (1 pointer, 2 slice)
tells the back end to use words. A user's own `record` called `RawPointer` stays an ordinary object.

## Where an object is allocated

No allocation in: `read`/`write`, `offset`, `at`, `pointer`, `raw`, slice indexing and slicing,
`.address`, `.length`, comparison, passing and returning.

A value is boxed into a `record` where an object is needed: an element of `Array`, `List` or `Map`, a
tuple, a closure, `Any`, a field of a class, record or struct (a temporary design: reading does not
allocate, writing does), and printing. Null stays an empty reference.

## GC safety

The collector runs only when an object is allocated, or when the memory limit is passed after adding an
element (then the runtime pins the collection being grown), and moves nothing. The question at each place is
whether an allocation happens between making an object and something the collector sees holding it. So every boxed object is put in one of two root slots of the
function's frame until the runtime takes it, and every new collection is rooted before its elements
are added. Two slots are enough because no runtime call takes more than two freshly boxed objects
(key and value of a `Map`, both sides of `assert a == b`). Values wrapped in `Any` go to registers
that have their own slots.

Every place that boxes, in `selfhost/Llvm.nw`:

| Place | After the box | What holds it |
| --- | --- | --- |
| `add` to Array or List, `contains`, `Map.has`/`remove`, tuple and closure elements | one runtime call takes it | `%bx0` until the call, then the collection |
| setting a `Map` entry | a value after a key that may be an object | key in `%bx0`, value in `%bx1` |
| a failing `assert a == b` | two values, then a call that writes them | `%bx0`, `%bx1` |
| `wrap` to `Any` or an interface | the result in a register | `%bx0`, then the register's frame slot |
| field write | stored directly into the object | the object |
| `echo!`, conversion to text, `Decimal.toFixed` | `nawa_rt_show` reads it and builds the text | `%bx0` for the whole call |

**Invariant:** every argument of `nawa_rt_show` is a GC root for the whole call.

This is an argument about the code as written, not a formal proof, and the compiler does not check it.
`tests/native/values.nw` and `tests/native/roots.nw` run every boundary under `NAWA_GC_STRESS`. A new
use of `box` in `selfhost/Llvm.nw` must be added to the tests.

## OwnedBuffer and View

- The block is outside the GC: element count, element width and bytes (`src/owned.rs`). In a built
  program the handle is its address, carried by a small GC object.
- `View` and `MutableView` have no representation of their own: they are the same object reference.
  Nothing is allocated or copied, and all restrictions are compile-time.

### Ownership diagnostics with --check-memory

In this mode the handle of a built program is not the address: it is a slot and a generation in the
same table the VM uses (`src/owned.rs`), reached through separate `nawa_rt_checked_owned_*`
functions. A normal build calls the unchecked functions and contains none of this. See
[Ownership](OWNERSHIP.md#run-time-diagnostics).

## Measurement

A loop of 20 million rounds of `at`, slicing and `offset`, Linux x86-64:

| | Time | GC collections |
| --- | --- | --- |
| before (an object per value) | 3.0–3.6 s | 247 |
| after | 0.3–0.4 s | 0 |

## Known limits

Sizes, alignment and the address and slice types are in `selfhost/Target.nw`; the only target is
x86-64. `Llvm.nw` still writes `i64` for an address, and `selfhost/Pointers.nw` computes it as `Int`.

## Foreign slices and lent buffers

A `ForeignSlice of T` is the same two words as a `Slice of T` (address and length); only its type differs.
NIR is unchanged (version 5). The items of an `OwnedBuffer` are held in 64-bit words, so their address is
aligned for every item type; an empty buffer has an aligned address that is not null.
