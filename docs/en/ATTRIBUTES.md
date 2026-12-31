# Attributes and warnings

[English](ATTRIBUTES.md) | [العربية](../ar/ATTRIBUTES.md)

**Status:** warnings, `@unused`, `@deprecated` and `@suppress` are **implemented** in the NAWA front
end. Everything else here is not.

## Warnings

Off by default, so a build that succeeded does not change:

```text
nawa --warnings program.nw
nawa --warnings build program.nw -o program
nawa --warnings-as-errors program.nw
```

Or the environment variable `NAWA_WARNINGS=1` (or `error`).

| Code | Category | Meaning |
| --- | --- | --- |
| NW001 | `unused` | A local variable (`var`, `const`, `let`, `auto`, `mut`, `immut`) is never read |
| NW002 | `deprecated` | A call of a `@deprecated` function |

Form: `file:line:column: warning: [NW001] message`. A name starting with `_` is not reported. No code
is removed: `var x = readSensor();` still calls the function.

## Attributes

| Form | Written before | Effect |
| --- | --- | --- |
| `@unused` | a statement or a function outside classes | silences `unused` |
| `@suppress(unused, deprecated)` | a statement or a function outside classes | silences the listed ones |
| `@deprecated` or `@deprecated("use add")` | a function outside classes | every call gives NW002 |
| `@export` or `@export("c_name")` | a top-level function | C can call it in a [library](EXPORTS-RFC.md); an error in any other build |

- An unknown attribute or category is an error.
- `suppress` silences warnings only; it never skips an error (types, definite assignment, ownership,
  memory).

## Limits

- No attributes on methods, classes, fields or parameters.
- `@deprecated` does not cover method calls or taking the function as a value.
- No warning for unused parameters or imports.

## Not implemented

| Kind | Examples |
| --- | --- |
| Diagnostic | `nodiscard` |
| Optimization hint | `inline`, `noinline` |
| Memory layout | `align`, `packed` |
| Semantic | `pure` |
