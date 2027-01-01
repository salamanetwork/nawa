# NIR: the intermediate representation

[English](NIR.md) | [العربية](../ar/NIR.md)

Status: **implemented.** NIR is the only path from the front end to both back ends. It began as a
design for the Rust compiler; the NAWA front end uses the same form (`selfhost/Nir.nw`,
`selfhost/Lower.nw`).

## 1. Idea

```
checker → lowering → NIR ─┬─> bytecode ─> VM
                          └─> LLVM IR
```

NIR is the last place where the meaning of NAWA is. A back end reads it only and never sees the syntax
tree. The VM did not change in M2: the same bytecode is generated from NIR instead of from the tree.

## 2. Rules

1. Every register and local has a written type.
2. Nothing is implicit: conversions, range checks, contracts and error paths are instructions.
3. A function is a set of blocks; each block ends with a jump, `ret` or `throw`.
4. Locals are slots that are read and written (not SSA); LLVM builds SSA itself.
5. Every instruction carries its source line, for error messages.

## 3. Types

| NIR | NAWA |
|---|---|
| `i64` `u64` `f64` `f32` `bool` `char` | `Int` `UnsignedInteger64` `Float` `Float32` `Bool` `Char` |
| `dec` `str` | `Decimal` `String` |
| `obj C` | class, record or enum |
| `array T` `map K V` `tuple (..)` `list` | collections |
| `fn (..) -> T` | functions as values |
| `opt T` | `T?` |
| `any` | `Any` |

Sized types such as `Byte` stay `i64` in NIR, with a `fit` instruction.

## 4. Instructions (main groups)

| Group | Examples |
|---|---|
| Constants and movement | `const` `load` `store` |
| Arithmetic (the type is part of it) | `add.i64` `add.dec` `add.str` `lt.f64` |
| Checks | `fit byte` `require` `ensure` `invariant` `assert` |
| Conversion | `int_to_dec` `wrap` `unwrap` `is C` `parse.i64` |
| Objects and collections | `new` `getfield` `setfield` `index` `setindex` `slice` `len` |
| Calls | `call f` `callvirt slot` `calliface name` `callvalue` `native Builtin` |
| Control | `jump` `branch` `ret` `throw` |

A call that may throw has two exits: `call f(..) -> ok b2, error b7`.

## 5. Example

```
function total(prices as Array of Int) as Int
    requires prices.length > 0
    var sum = 0;
    for p in prices do
        sum += p;
    end
    return sum;
end
```

```
fn total(%prices: array i64) -> i64
  locals $sum: i64, $i: i64
b0:
  %0 = len %prices
  %1 = gt.i64 %0, 0
  require %1                     ; line 2
  $sum = const.i64 0
  $i = const.i64 0
  jump b1
b1:
  %2 = load $i
  %3 = len %prices
  branch lt.i64 %2, %3 ? b2 : b3
b2:
  %4 = index %prices, %2
  $sum = add.i64 (load $sum), %4  ; overflow is an error
  $i = add.i64 %2, 1
  jump b1
b3:
  ret (load $sum)
```

`nawa ir file.nw` prints this form (legacy front end).

## 6. Generic functions

Each set of types gets its own copy (monomorphization), so the result is fast and every value's type
is known to the GC. In the Rust compiler, after 200 copies the copy with `any` types serves the rest.

*History.* The problem this solved: generic **classes** already got a copy per set of types, but generic
**functions** and `extend` methods on `Array of T` were compiled once without knowing `T`. That works on the
VM and not with a typed NIR. The alternative, treating every `T` as `any` at run time, gives smaller code
that is slower and complicated in LLVM. The cost of copies is a larger file, and a function that makes
types without end is an error at a limit, as for classes.

## 7. Verifier

A function checks NIR after it is generated: instruction types, closed blocks and registers defined
before use. It runs in all tests, so a mistake in lowering shows where it is made instead of as odd
behaviour in the VM. The NIR module reader runs its own checks: see [NIR module](NIR-MODULE.md).

## 8. Implementation steps (milestone M2, complete)

The old compiler stayed the default until the last step, and the new one was tried beside it.

| # | Step | Finished when |
|---|---|---|
| 2.1 | NIR structures, printing and the verifier | the verifier refuses wrong NIR written by hand |
| 2.2 | lowering of numbers, conditions, loops and functions, and bytecode from it | programs of this part give the same output as before |
| 2.3 | texts, collections, classes and contracts | as above |
| 2.4 | errors, lambdas, `match` and generics | as above |
| 2.5 | REPL and `nawa test` | all tests pass with the new compiler |
| 2.6 | compare speed, then delete the old compiler | no more than 10% slower |

Each step was its own commit and had to pass CI on Windows and Ubuntu.

M2 ended with all six steps done. NIR is the only path, the old compiler is gone and there is no
`NAWA_NIR` switch. `src/compiler.rs` only orders the functions; all code comes from `nir::lower`, then
`nir::verify`, then `nir::bytegen`. The old compiler's output is kept in `src/nir/expected` and the tests
compare against it. `nawa ir file.nw` prints the functions that have a name.

## 9. Decisions that were asked of the owner

1. **A copy per set of types for generic functions** (section 6). Recommended: yes.
2. **The VM stays stack based** in M2, to be changed later if speed requires. Recommended: yes.
