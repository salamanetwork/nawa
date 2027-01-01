# Callbacks (function values)

[English](CALLBACKS.md) | [العربية](../ar/CALLBACKS.md)

What function values can do today, what they cannot, and what they cost. The tests are
`tests/callbacks.rs`; every program there gives the same words on the front end written in Nawa, on
the Rust front end, on the VM and built natively with `NAWA_GC_STRESS=1`.

## Capability matrix

The four columns of the audit (Nawa front end, legacy front end, VM, native) agreed in every row, so
one status is given.

| capability | status |
| --- | --- |
| named functions as values and arguments; function types | Implemented and verified |
| lambdas: written or inferred parameter types, `=>` or block form | Implemented and verified |
| functions returning functions; nesting; recursion through a collection | Implemented and verified |
| in variables, fields, arrays, maps, channels | Implemented and verified |
| nullable function values | Partially: through `type Step = function(Int) as Int;` then `Step?` |
| capture by copy, or shared when a function value changes the variable | Implemented and verified (defect fixed) |
| generic functions and classes taking callbacks; comparators, selectors, reducers, visitors | Implemented and verified |
| untyped lambda written before the argument that fixes `T` | Implemented and verified (defect fixed) |
| local names that match a generic function's name | Implemented and verified (defect fixed) |
| inferring `T` of a function that is copied per type | Missing: write `name of T(...)` |
| a generic method with its own `of U` building `Box of U` | Missing |
| a generic function as a value | Partially: `name of Int`, not from the expected type |
| method references (`object.method`, `Class.method`) | Missing: write a lambda that calls it |
| a function with `throws` as a value; a lambda that throws | Requires design |
| `requires` / `ensures` on a lambda | Missing: contracts stay on named functions |
| owned buffers or borrowed values inside a lambda | Refused by the ownership rules |
| `ref` parameters used by a function value | Refused by the parameter rules |
| passing a Nawa function to C | Built programs, during the call only: [FFI Phase 3](FFI-CALLBACKS-RFC.md) |

## Rules to know

- A lambda cannot change `self`, and cannot change a `for`, `catch` or `case` name, or a parameter
  of the lambda around it.
- A shared variable of a nullable type is not narrowed by `!= null`, because a call in between may
  change it. Copy it into another variable first.
- Tasks take turns, one at a time, so a shared variable changed by two tasks has no data race; the
  order of the changes follows the order the tasks run in.
- A call through a function value counts as one call. A budget kept by an algorithm (for example the
  number of nodes a search opens) does not limit the work done inside its callbacks.

## Cost

Best of 7 runs on one Linux x86-64 machine; time and peak memory. They are measurements of one
machine, not promises.

| program | VM | native |
| --- | --- | --- |
| 5,000,000 direct calls | 0.86 s, 20 MB | 0.006 s, 15 MB |
| the same through a named function value | 0.99 s, 20 MB | 0.039 s, 15 MB |
| through a lambda that captures nothing | 1.03 s, 20 MB | 0.028 s, 15 MB |
| through a lambda that captures one value | 1.23 s, 20 MB | 0.059 s, 15 MB |
| generic function, one function value reused for every call | 0.86 s, 20 MB | 0.029 s, 15 MB |
| generic function, a new function value for every call | 1.53 s, 20 MB | 0.69 s, 21 MB |
| stable merge sort of 100,000 numbers with a callback | 1.00 s, 22 MB | 0.14 s, 19 MB |
| 2,000,000 capturing function values made and dropped | 0.69 s, 20 MB | 0.36 s, 21 MB |

The native direct loop is short enough for clang to remove most of it. A lambda written inside a loop
makes a new value on each pass, also when it captures nothing; write it before the loop when the
loop is hot. Memory is reclaimed: with `NAWA_MAX_MEMORY` of 16,000,000 bytes the allocating programs
finish, and keeping 10,000,000 function values alive under a 32,000,000 byte limit stops with
`memory limit exceeded` on the VM and natively.

## For the standard library

- Can be relied on: generic comparators, predicates, key selectors, transformations, reducers,
  visitors and event handlers, stored in generic classes, over user types.
- Write the type arguments for recursive or composed generic algorithms.
- Take `function(T) as R` only for callbacks that cannot fail by `throw`; return `Result of R` from
  the callback when they can.
- Accept lambdas where a method reference would be wanted.
- A verified sample of these algorithms is `tests/callbacks/workload.nw`.

The open design points are in [the proposal](CALLBACK-CONTRACTS-RFC.md).
