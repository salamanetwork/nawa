# Parameters

[English](PARAMETER-SYSTEM.md) | [العربية](../ar/PARAMETER-SYSTEM.md)

**Status:** `mut`, `immut`, `by value`, `by reference`, `ref` and `params` are **implemented** in the
NAWA front end. `take`, `borrow` and `borrow mut` pass owned buffers and are described in
[Ownership](OWNERSHIP.md).

## mut and immut

```nawa fragment
function f(mut x, mut y as Int, immut z)
```

- `mut x` without a type is `Any`. `mut y as Int` is an ordinary parameter (parameters can already be
  assigned).
- `immut`: not assigned again inside the function. It does not freeze the object referred to.
- A parameter without a modifier behaves as before.

## by reference

```nawa
function calculate(immut x as Int by value, mut y as Int by reference)
    y = x * 2;
end

var total = 0;
calculate(10, ref total);
```

- The variable becomes a shared box, so changes are seen at once and remain even if the function
  leaves with an exception.
- `ref` is **contextual**: `var ref = 1;` works.
- `ref` accepts a local variable that has a value (`var x = ...`, a `let`/`mut` with a value, or a
  parameter). Not fields, array elements, `const` or temporaries.
- `let` and `immut` can be passed only to `immut ... by reference`.
- The type must match exactly: not `Int` to `Any` or `Int?`.
- Refused: the same variable twice in one call; a function value or `defer` using a `by reference`
  parameter; passing it to `spawn`; taking the function as a value.
- First version: functions outside classes only, without `of` and without defaults. Named arguments
  work: `swap(b = ref x, a = ref y)`.
- `by reference` is not yet checked by the borrow checker.

## params

Works in class, static and interface methods, constructors, generic classes, and after a default:

```nawa fragment
function tagged(tag as String = "t", params n as Array of Int) as String
```

Positional arguments fill the fixed parameters first, then `params`. Passing by name (`n = some`)
gives the array itself. A call through a function value has no `params`: pass an array.
