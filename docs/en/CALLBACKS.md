# Callbacks (function values)

[English](CALLBACKS.md) | [العربية](../ar/CALLBACKS.md)

What function values can do today, what they cannot, and what they cost. The tests are
`tests/newfront/lambdas.nw` and `methodrefs.nw` (front end written in Nawa only), and `tests/callbacks.rs`; every program of the latter gives the same words on the front end written in Nawa, on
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
| nullable function values | Implemented: `function?(Int) as Int` |
| capture by copy, or shared when a function value changes the variable | Implemented and verified (defect fixed) |
| generic functions and classes taking callbacks; comparators, selectors, reducers, visitors | Implemented and verified |
| untyped lambda written before the argument that fixes `T` | Implemented and verified (defect fixed) |
| local names that match a generic function's name | Implemented and verified (defect fixed) |
| inferring `T` of a function that is copied per type | Missing: write `name of T(...)` |
| a generic method with its own `of U` building `Box of U` | Implemented and verified |
| a generic function as a value | Implemented in the front end written in Nawa: `name of Int`, or from the expected function type. One with a constraint such as `T as Number` is only called |
| method references (`object.method`, `Class.method`) | Implemented in the front end written in Nawa: see below |
| a block lambda with no `as`: the return type from the place or the first `return` | Implemented in the front end written in Nawa |
| a function with `throws` as a value; a lambda that throws | Implemented in the front end written in Nawa: `function throws(A) as R` |
| `requires` / `ensures` on a lambda | Missing: contracts stay on named functions |
| owned buffers or borrowed values inside a lambda | Refused by the ownership rules |
| `ref` parameters used by a function value | Refused by the parameter rules |
| passing a Nawa function to C | Built programs, during the call only: [FFI Phase 3](FFI-CALLBACKS-RFC.md) |

## Method references and unwritten return types

These two are in the front end written in Nawa. The legacy front end refuses them.

```nawa
import Nawa.IO;

class Counter
    public
        property step as Int = 10;

        function add(a as Int) as Int
            return a + self.step;
        end

        static function twice(a as Int) as Int
            return a * 2;
        end
    end
end

function apply(f as function(Int) as Int) as Int
    return f(1);
end

function main()
    var c = new Counter();
    echo! apply(c.add);
    echo! apply(Counter.twice);
    echo! apply(function(a)
        return a * 7;
    end);
end
```

- `object.method` reads the object once, when the value is made, and keeps the object (not a copy).
  Each call is an ordinary method call: overriding, `requires`, `ensures` and invariants apply.
- A private method can be referred to only where it can be called.
- Refused: a generic method, a method that `throws`, a method with a `ref` or `params` parameter,
  and a method of a struct (the value would hold a copy). Methods added by `extend` and methods of
  built-in types are not method references.
- A block lambda with no `as` returns what the receiving place says. Where that says nothing (or
  names a generic type), the first `return` decides, and a body with no `return` gives nothing back.
  With `=> value` where `T?` is expected, a `T` is accepted.

## Functions that may throw

`function throws(Int) as Int` is the type of a function whose call may end with an `Error`.
(`throws` is inside the type, so `as function throws(Int) as Int` is never read as the `throws`
clause of the function being declared.) Front end written in Nawa.

```nawa
import Nawa.IO;

function half(a as Int) as Int throws Error
    if a % 2 != 0 then
        throw new Error("odd ${a}");
    end
    return a / 2;
end

function apply(f as function throws(Int) as Int, a as Int) as Int throws Error
    return f(a);
end

function main()
    try
        echo! apply(half, 8);
        echo! apply(half, 3);
    catch e as Error
        echo! e.message;
    end
end
```

- Calling such a value is like calling a function that `throws Error`: use `try`, or declare
  `throws`. The type names no particular error class, so `catch e as Error` is the one that covers
  it; a narrower `catch` may be written before it.
- A function that cannot fail may go where a throwing one is wanted, never the other way round.
  Arrays, maps and other containers of the two types are different types.
- A named function or method that `throws` has this type as a value. A lambda may throw only where
  this type is expected: `var f as function throws(Int) as Int = function(x) => half(x);`.
- `spawn` of such a value is refused, and so are giving it to a library method that takes a plain
  function (`map`, `filter`, ...) and giving it to C.
- Errors keep their class, message and stack. Contracts of the function called are checked at
  each call.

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
- `function(T) as R` is for callbacks that cannot fail by `throw`. Take `function throws(T) as R`
  when they may, or have the callback return `Result of R`.
- A verified sample of these algorithms is `tests/callbacks/workload.nw`.

The open design points are in [the proposal](CALLBACK-CONTRACTS-RFC.md).

## A generic function as a value

Where a function type is expected, the name of a generic function means a function value that calls it:
`same` stands for `function(a) => same(a)`, with the parameter types of the expected type. Front end written
in Nawa.

```nawa
import Nawa.IO;

function same of T(value as T) as T
    return value;
end

function apply(f as function(Int) as Int) as Int
    return f(2);
end

function main() as Void
    var f as function(String) as String = same;
    echo! f("a");
    echo! apply(same);
end
```

```text
a
2
```

- The expected type must fix every type parameter. `var f = same;` still needs `same of Int`.
- A generic function with a constraint is copied for each type and cannot be a value. Write a function
  value around a call.
- A generic method is not a method reference; write a function value.

