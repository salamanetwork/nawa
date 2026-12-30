# Optional semicolons

[English](OPTIONAL-SEMICOLONS.md) | [العربية](../ar/OPTIONAL-SEMICOLONS.md)

**Status:** **implemented** in the NAWA front end. The legacy Rust front end still requires `;`, so the
code in `selfhost/` writes them.

## Rule

`;` ends a statement as before, and may be left out **at the end of a line**.

```nawa
var x = 10
var y = 20
var a = 1; var b = 2      // on one line the ';' between them is required
```

The parser takes as much of the expression as it can **before** asking for `;`. New acceptance
happens only where there used to be an `expected ';'` error, so no working program changes meaning.

## Lines that continue

| Start of the next line, or end of the previous | Result |
| --- | --- |
| A line ending in an operator, `,` or an open bracket | continues |
| A line starting with `.`, `?.` or an operator | continues |
| A line starting with `(` or `[` | **continues** (call or index). To start a new statement with a bracket, end the previous one with `;` |
| `return`, then an expression on the next line | returns the expression |
| `return`, then `end`, `else`, `case` or `catch` | no value |

## Where ; is still required

Here `;` means "no body":

- an interface, `abstract` or `external` function without a body;
- `record P(x as Int);` without a body.

## Words that stay on one line

`else if`, `throws` with its first name, `move x`, `borrow x`, `borrow mut x`, `borrow x as view` and
`owned Buffer` must not be split. Splitting one is a compile error; the one exception is an `if`
meant to be nested under `else`, which is valid with its own `end`. Layout in general is in the
[style guide](NAWA-STYLE-GUIDE.md).

## Verification

After removing the line-end semicolons from 56 files of `examples/`, `tests/` and `bench/`, 54 gave
the same NIR module (apart from internal names of anonymous classes); the other two contain the two
cases above. Test: `tests/newfront/semicolons.nw`.

A warning for a line starting with `(`, `[` or `-` is not implemented.
