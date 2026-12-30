# Variables: let, auto, mut, immut and Unknown

[English](VARIABLE-SYSTEM.md) | [العربية](../ar/VARIABLE-SYSTEM.md)

**Status:** approved (29 December 2026) and **implemented** in the NAWA front end (VM and native).
The legacy Rust front end does not know these words.

## Meaning

| Declaration | Binding | Type |
| --- | --- | --- |
| `var`, `const` | as before | as before |
| `let` | assigned once, at once or later | inferred or written |
| `immut` | same as `let` | same |
| `auto` | can be assigned again | deferred static inference |
| `mut` | can be assigned again | `Any` when not written |

- `let` does not freeze the object the variable refers to.
- `Unknown` is a compile-time state, not a type or a value. `= Unknown` marks "value comes later". It
  never reaches NIR.
- Deferred values exist for local variables only.

## Writing

```nawa fragment
let a = 5;                  // value now, type from the value
let b;                      // like: let b = Unknown;  and  let b as Unknown;
auto c as Unknown;
mut d;                      // Any
mut e as Int = 10;
immut g as Array of Int = [1, 2];
let p as Point = new(4);
```

## Definite assignment

Applies to `let`, `immut`, `auto` and `mut` only.

- Reading needs a value on **every** path that reaches the read: `if`, `match`, loops, `break`,
  `continue`, `return`, `throw` and `try`.
- `let`/`immut`: assignment is allowed only where the variable is **certainly unassigned**, so
  assigning inside a loop to a variable from outside it is an error.
- After a `while` other than `while true`, and after `for`, assignments inside are not guaranteed.
- In `catch`, what was assigned inside `try` is not guaranteed (and may have happened, so a `let` is
  not assigned again).
- A `match` without `else` is exhaustive only when its cases (without `when`) cover all values of one
  `enum`, or `true` and `false`.
- A function value that captures the variable needs it to have a value when it is created. A `let`
  cannot be assigned from inside it or from a `defer`.

## Deciding the type

- The first assignment in code order decides the type; later ones must be **the same type** (`null` is
  accepted when the type is `T?`).
- A first value of `null` or `Void` is an error: write the type (`auto x as String?;`).
- No automatic conversion to `Any`, and no union types.

## Compatibility

`let`, `auto`, `mut` and `immut` are **contextual**: keywords only at the start of a statement and
followed by a name. Programs using them as names keep working (tested).

## Limits

- Local variables and statements outside functions only; not fields or parameters (see
  [Parameters](PARAMETER-SYSTEM.md)).
- A function value cannot change a variable that was declared without a value.
- The REPL does not remember "assigned once" between inputs.
- The unused-variable warning is `nawa --warnings` (NW001), see [Attributes](ATTRIBUTES.md). No code is
  removed.
