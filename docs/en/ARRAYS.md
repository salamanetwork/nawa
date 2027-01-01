# Arrays

[English](ARRAYS.md) | [العربية](../ar/ARRAYS.md)

**Status:** deeply nested arrays (`Array with depth`), rectangular arrays and compact storage of
basic types are implemented, in the NAWA front end only (VM and `nawa build`).

## Dynamic arrays

`Array of T` is dynamic and may be nested and jagged. It has literals, `add`, `insert`, `removeAt`,
`contains`, `sort`, `join`, copying slices, and `map`, `filter` and the other functions of the
library. A variable refers to its array: `var b = a;` does not copy.

## Deeply nested

`Array with depth N of T` is **the same type** as `Array of Array of ... T`. N is a written number
from 1 to 64 (named constants are not supported). `with`, `depth` and `rank` are not reserved words.
Inner arrays are not created automatically.

## Rectangular

```nawa fragment
var vector as Array of Int[100];                 // 100 zeros
var matrix as Array of Int[10, 20];              // [rows, columns]
var cube as Array of Double[10, 20, 30];
var d as Array of Double[rows, columns];         // sizes known at run time
var names as Array of String[2, 2] = "x";        // the starting value of every element
matrix[2, 5] = 100;
matrix[2, 5] += 1;

function trace(m as Array with rank 2 of Double) as Double   // a type without sizes
var cube40 as Array with rank 40 of Int;                     // a type only: creates nothing
```

- **Type:** the rank (1 to 64) and the element type are part of the type; the sizes are not.
  `Array of Int[100]` is `Array with rank 1 of Int`, not `Array of Int`: its size is fixed and it has
  no `add`.
- **Creation:** by writing the sizes. The internal constructor cannot be called.
- **Storage:** contiguous, row-major: the last index changes fastest.
- **Members:** `rank`, `length`, `isEmpty`, `shape()`, `strides()`, `fill(value)`, `copy()`,
  `toArray()`, `nested()`, `reshape(...)`, `get(...)`, `set(..., value)`. For rank 2 only: `row(i)`,
  `column(j)`, `transpose()`. All of these that return arrays return **copies**, not views.
- A type without sizes allocates nothing, and the variable needs a value before use.
- `Array of Double[,]` is not implemented; write `with rank`.

## Rules

| Topic | Rule |
| --- | --- |
| Assignment | The variable refers to the array. `var b = a;` does not copy |
| Parameters and return | The same reference, no copy |
| Copy | `copy()` makes a new array of the same shape. Elements that are objects stay shared (shallow) |
| Deep clone, move | Not available. There is no implicit deep copy |
| Equality | `==` is refused, as for `Array` |
| Literals | `var m as Array of Int[2, 2] = [[1, 2], [3, 4]];` at the declaration only, with numeric sizes; every dimension is checked at compile time |
| Initialization | The zero of the type: `0`, `0.0`, `false`, `""`, `'\0'`, and `null` for `T?`. Other types need `= value` |
| `= value` for an object type | The **same** object in every element |
| Generics | Work inside generic classes and functions, with the types written: `total of Int(m)` |
| Zero sizes | Valid: `length` is 0, `isEmpty` is true, any index is an error |
| Shape compatibility | By type only (rank and element). Different sizes are checked at run time |
| Failed creation | Negative size, overflow of the product, or over the memory limit: fatal error with the line |
| Bounds | Every index is checked against its dimension; the message gives the dimension (from 0) and its size |
| Writing from outside | An array in another object's field cannot be written as `other.m[i, j] = v` |

**Not supported yet:** sizes on a class field (write the `with rank` type and assign in the
constructor), `^` with more than one index.

## Element factory: each

```text
var numbers as Array of Int[100] = each function(index) => index * 2;
var points as Array of Point[2, 2] = each function(row, column) => new Point(row + column);
```

- `each` is contextual: it has this meaning only after `=` in a declaration with sizes, before
  `function` or a name.
- The function takes as many parameters as the rank. It is evaluated once, then called for every
  element in row-major order. With a zero size it is not called.
- `= value` without `each` is one shared value, evaluated once.

## Reading in order and printing

- `for x in m`: all elements row-major, over a **copy** of the elements.
- `m.nested()`: arrays inside arrays with the same values.
- `echo!(m)` and `"${m}"` print the shape of `nested()`. An array **of** rectangular arrays, and a
  nullable rectangular array, cannot be printed directly.

## Metadata and reshape

```text
var m as Array of Int32[2, 3] = [[1, 2, 3], [4, 5, 6]];
m.elementSize;      // 4
m.dataByteSize;     // 24
var r = m.reshape(3, 2);   // [[1, 2], [3, 4], [5, 6]]
```

| Measure | Meaning | Available |
| --- | --- | --- |
| Logical size | `elementSize` and `dataByteSize = length * elementSize` | Yes, the same on the VM and native |
| Real storage | What the elements take in memory (the VM does not pack; native packs numeric types) | No |
| Runtime overhead | Headers and the wrapper object | No |

`elementSize`: 1 for `Bool`, `Byte`, `Int8`, `AnsiCharacter`; 2 for `Short`, `Word`,
`WideCharacter`; 4 for `Int32`, `UnsignedInteger32`, `Float32`, `Char`; 8 for `Int`, `Float`,
`UnsignedInteger64`. Other element types do not have these properties (compile error), and neither do
dynamic arrays yet.

`reshape(d0, d1, ...)` takes two sizes or more (use `toArray()` for one dimension). The result is an
**independent** row-major copy. A negative size, overflow or a different element count is a fatal
error.

## Compact storage

`runtime/storage.rs` sets the element layout of **every** array in a native program:

| Type | Bytes per element | Widened to 8 bytes by |
| --- | --- | --- |
| `Bool`, `Byte`, `Bit`, `AnsiCharacter` | 1 | zeros |
| `Int8` | 1 | sign |
| `Short` | 2 | sign |
| `Word`, `WideCharacter` | 2 | zeros |
| `Int32` | 4 | sign |
| `UnsignedInteger32`, `Char` | 4 | zeros |
| `Float32` | 4 | `f32` to `f64` |
| `Int`, `UnsignedInteger64`, `Float` | 8 | |
| `T?`, strings, objects, `List`, `Map`, tuple | 16 | |

- The type checker records the exact element type of each `[...]`, and lowering emits `newpacked`
  ([module version 5](NIR-MODULE.md)). Reading, writing and growing need no information: the array
  knows its layout.
- **No value is cut:** a value that would not come back unchanged from the narrow form turns the
  whole array into 16-byte elements first.
- The VM does not pack and gives the same results.
- Compact does **not** mean the address may be given to C: `add` can move it.
- A `native record` inside an array is not started.

- The storage descriptor (in the runtime) is the width and the way of widening, sign included; alignment
  equals the width. The collector reads only 16-byte elements.
- `Float32(1)` from an `Int` is not built yet (`not yet: llvm: i64 into Float32`), a limit older than this.

## Typed load and store (design only, not implemented)

Today every `data[i]` is a runtime call that reads the descriptor. If measurement proves the need:

1. NIR: `load.elem <layout>` and `store.elem <layout>` after an explicit index check, with the same layout as
   `newpacked`.
2. The data address must stay fixed during the access; `add` moves it, so it is read again after any call.
3. The layout must be known at compile time, so automatic widening is dropped for these types or its check
   stays.
4. The back end emits `getelementptr`, `load` and `sext`/`zext`/`fpext`, without depending on the syntax tree.

## Measurements (29 December 2026)

`python3 bench/newfront/arrays/run.py <nawa>`: median [min to max] of 5 after a warm-up, Linux
x86-64, 2 CPUs, clang 18.1.3 (timings on this machine vary).

| Program | Time | Memory |
| --- | --- | --- |
| 16 million `Byte` | 0.49 s [0.45–0.50] | 18 MB (was 157, before packing 279) |
| 4 million `Short` | 0.16 s [0.15–0.17] | 16 MB |
| 4 million `Int32` | 0.10 s [0.09–0.14] | 18 MB |
| 4 million `Int` (dynamic) | 0.13 s [0.12–0.14] | 33 MB (was 96) |
| 4 million `Int?` | 0.16 s [0.15–0.18] | 96 MB |
| A million `String` (same text) | 0.04 s [0.04–0.05] | 26 MB |
| Array of arrays 2000×2000 | 0.23 s [0.20–0.23] | 35 MB |
| Rectangular 2000×2000 | 0.35 s [0.30–0.48] | 33 MB |

The build is plain `nawa build`, with one warm-up run that is not counted. Rectangular arrays are still slower
than arrays of arrays; this is what justifies typed load/store and removing the virtual call, and the share of
each has not been measured.

## How it works, and what is planned

`selfhost/Grids.nw` writes one generic class per rank used, so the back end knows nothing about them
except one native for the bounds message. The sizes are also kept in fields, so an index check is two
comparisons in the code and the runtime is called only on an error. If initialisation fails, the program never
sees the array, because the constructor did not return, and the collector frees what was made. Planned, not implemented: typed load and store
instructions in NIR (today every `data[i]` calls the runtime), views and slicing without copies,
strided views, native arrays of records, owned arrays, FFI for arrays, SIMD, and a `Nawa.Numerics`
library (vector, matrix and tensor operations, statistics, sparse data).

| Item | Where | Status |
| --- | --- | --- |
| Dynamic, nested, jagged, `with depth` | compiler core | done |
| Fixed-size, multidimensional, run-time dimensions, rank, shape, strides, bounds, initialization | compiler core | done |
| `copy`, iteration, literals at declaration, `each`, `reshape`, `transpose` (rank 2) | core and library | done for rectangular |
| Compact storage of numbers, `Char`, `Bool` | compiler core | done (native) |
| Compact storage of native records; typed NIR access | compiler core | not started (design only) |
| Views, slicing views, strided views, owned and native arrays | compiler core | after ownership |
| `elementSize` and `dataByteSize` for dynamic arrays; printing nullable or nested rectangular arrays; rectangular literals elsewhere; `reshape(n)` | compiler core | follow-up |
| Broadcasting, tensor operations, statistics, sparse | `Nawa.Numerics` | later |
