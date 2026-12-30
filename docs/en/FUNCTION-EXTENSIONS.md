# Function extensions

[English](FUNCTION-EXTENSIONS.md) | [العربية](../ar/FUNCTION-EXTENSIONS.md)

**Status:** **experimental.** A limited proof of concept is implemented in the NAWA front end.
Extending it to methods and interfaces needs the owner's decision.

```nawa fragment
function sum(x as Int, y as Int) as Int
    return x + y;
end

extend function sum(x as Int, y as Int, scale as Int = 1, offset as Int = 0) as Int
    return base(x, y) * scale + offset;
end
```

## Rules

1. The extension is a **new function** that calls the original with `base(...)`. The original, its ABI
   and its contracts do not change.
2. **The original has priority:** a call goes to the extension only when the original **cannot accept
   it**: more arguments, or a parameter name it does not have.
3. It repeats the original's parameters with the same names, types and order, adds parameters that
   **all have defaults**, and returns the same type.
4. It is visible only in the **file that declares it**.
5. Two extensions of one function are a compile error.
6. `base` is that specific original. Inside the extension, calling its own name with extra arguments
   is deliberate recursion.
7. A function value (`var f = sum;`) gives the original.

## Refused

An original with `params`, generics, methods and interfaces.

## Open questions

1. An explicit syntax to call the extension (needed for a variadic original, or to use its defaults
   without passing a new argument), for example `sum.extended(1, 2)`. Not implemented.
2. Is an extension visible to a file that imports it? The approved text allows it "explicitly" without
   choosing the syntax.
