# RFC: generics that need the types of expressions

[English](GENERICS-INFERENCE-RFC.md) | [العربية](../ar/GENERICS-INFERENCE-RFC.md)

Status: **option A is implemented; final acceptance waits for the review of the measurements
in section 8.** Sections 1 to 7 are the proposal as it was written; section 8 says what was built.

## 1. The problem

The front end makes the copies of generic declarations **before** it checks types:

```text
parse and load → macros → 'extend function' → bindings → type names → ownership → grids
→ GENERICS (copies) → pointers → desugar → CHECK (types) → lower
```

So the step that makes a copy sees only what is written. This gives today's limits:

| written | today |
| --- | --- |
| `new Box(5)` with no written type at the place | asks for `new Box of Int(5)` |
| `wrap(5)`, where `wrap of U` gives a `Box of U` | `write the types: wrap of ...(...)` |
| a generic method that gives or makes a `Box of U` | `a generic function cannot use 'Box of U'` |
| `maker.wrap of Int(5)` | not supported |

The checker already takes the types of an ordinary generic function from its arguments. Only the
cases where a **copy** depends on them fail.

## 2. Options

**A. Elaboration in rounds (recommended).** The checker, on meeting such a use, works out the types
from the arguments and records a request: "at this place, `wrap of Int`". The loader then builds the
program again from its sources with those types filled in, and checks it again, until there is no
new request. The order of the passes does not change.

**B. Make copies inside the checker.** The checker creates each copy when it needs it and goes on.
One round, but every earlier pass (type names, ownership, grids, pointers, desugaring) must then work
on one declaration at a time. This rewrites much of the front end.

**C. Explicit types only.** Only add `x.m of Int(a)` and copies of static and instance generic
methods. Small, but nothing is inferred.

| | A | B | C |
| --- | --- | --- | --- |
| infers from arguments | yes | yes | no |
| size of the change | medium | large | small |
| compile time | more rounds, only for programs that infer | one round | unchanged |
| main risk | many rounds on long chains | breaking passes that work today | does not solve the problem |

C is the first step of A: A needs the written form in order to fill it in.

## 3. Design of A

1. **Written form first.** `value.method of Int(x)` and `Type.method of Int(x)`. A generic method
   that needs a copy gets one per list of types, named like the copies of functions. Such a method is
   not virtual, as generic methods are today.
2. **What is inferred.** Type arguments of a function, a method or a constructor, from the
   **arguments** and, as today, from a written type at the place. Never from later uses.
3. **Rules.** Each type name must get exactly one type. If two arguments disagree, or none decides
   it, the program is refused and asked to write the types. No `Any`, no guessing from the form of a
   literal outside the checker.
4. **A request** is kept by source file, line and column, not by an internal number, so it survives a
   new build of the tree. Requests are only added, never changed.
5. **A body waiting for a request** is left at that point in this round; other bodies are still
   checked. A mistake is reported only in the round that has no new request, unless no request can
   repair it.
6. **Limits.** The limit of 200 copies stays. A limit of 16 rounds stops a chain that keeps asking,
   with a message that says to write the types.

## 4. What does not change

Programs accepted today keep their meaning and need one round. The module file (NIR), the VM, the
native back end and the C layout rules do not change. The old front end keeps refusing the new forms.

## 5. Risks and what must be measured first

- A body with many dependent inferred calls needs one round per step. A prototype must report the
  number of rounds and the compile time on the compiler itself, the standard library and the Stdlib
  incubation sources, before the design is accepted.
- Messages must stay the same whatever the number of rounds.
- Passes that keep global state must be reset between rounds.

## 6. Steps and acceptance

1. Written types for generic methods, with copies. Tests: `Box of U` made in a method.
2. Prototype of rounds for free functions; measurements.
3. Methods and constructors.

Each step: positive and refusal tests, the same result on the VM and built, GC stress, the whole
suite, and CI on Linux and Windows.

## 7. Not covered

Several constraints on one parameter, `Iterable`, `Stringifiable`, variance, higher-kinded types.
They do not depend on this decision.

## 8. What was built

**How it works.** The checker (`selfhost/Prepare.nw`) checks the program, collects requests,
rewrites the tree and checks again until there is no request. It does not load the sources again,
as section 3 had proposed: it rewrites the checked tree.

**What is inferred.** From the arguments: the types of a generic function, of a generic method that
makes a generic class, and of `new Box(5)`, through any number of constructors. Constraints
(`of T as Name`) are checked for the types that were inferred, as for written ones. Arguments that
disagree, or that decide nothing, are refused with a message that asks for the types.

**Identity.** One template with one list of types is copied once. A copy is named by its types
(classes) or by the request (functions and methods). The same sources give the same output.

**Limits.**

| limit | value | what it stops |
| --- | --- | --- |
| rounds for generic methods | 16 | a chain of methods that keeps asking |
| copies made from one declaration or from the whole program | 1000 | `Box of Box of T` without end |
| copies of functions and methods asked by the checker | 1000 | the same, through inference |

**Not done.**

- `Box.make(4)`, a static function of a generic class, does not infer `T`: write `Box of Int.make(4)`.
- Inside a generic declaration, `new Box(x)` needs the written type.
- A body stops at its first request, so `n` values that each need a new copy take `n + 1` passes
  over the program. The cost grows with the square of `n` (see below).
- The old front end refuses the inferred forms.

**Measurements.** `tools/measure_generics.py <nawa>` makes the programs and prints these. Linux,
2 cores, release build; seconds to run a small program, front end included.

| case | n | passes | copies | seconds | peak memory |
| --- | --- | --- | --- | --- | --- |
| each `new Box` holds the one before | 8 | 9 | 9 classes | 0.05 | 28 MB |
| the same | 24 | 25 | 25 classes | 0.08 | 28 MB |
| `n` different classes in one generic class | 50 | 51 | 51 classes | 0.21 | 28 MB |
| the same | 100 | 101 | 101 classes | 0.61 | 29 MB |
| the same | 250 | 251 | 251 classes | 3.9 | 30 MB |
| chain of generic methods | 16 | 17 | 16 methods | 0.06 | 27 MB |
| the same | 24 | stops at 16 rounds | | | |
| the compiler itself (`nawa build selfhost/module.nw`) | | 1 | 3 classes | 51 | 424 MB |

A program that infers nothing takes one pass. The compiler is such a program, so inference costs it
nothing. Set `NAWA_GENERIC_STATS=1` to see the numbers of any program.

