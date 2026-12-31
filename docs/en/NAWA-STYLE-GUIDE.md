# NAWA style guide

[English](../en/NAWA-STYLE-GUIDE.md) | [العربية](../ar/NAWA-STYLE-GUIDE.md)

How long code is broken over lines. It is a convention for people and for a future formatter.
**The compiler does not enforce it:** a line of any length compiles.

## Measures

| Property | Value |
| --- | --- |
| Target line length | 125 characters (configurable in tools) |
| Indentation | 4 spaces |
| Continuation | 4 more spaces |
| Operators | at the start of the continued line |
| Long lists | one item per line |

**How length is measured:** the number of Unicode code points in the line, indentation included, without
the line ending or a byte order mark. It is not the number of UTF-8 bytes. Wide or combining characters count
as their code points, so the width on a screen may differ.

## An example

```nawa
import Nawa.IO;

const LIMIT = 100;

class Counter
    invariant
        self.value >= 0
        and self.value <= LIMIT

    public
        property value as Int = 0;

        function add(
            amount as Int,
            times as Int = 1
        ) as Int
            requires
                amount >= 0
                and times > 0
            ensures
                self.value
                    == old(self.value)
                    + amount * times
            self.value += amount * times;
            return self.value;
        end
    end
end

function main()
    var counter = new Counter();
    var total =
        counter.add(5)
        + counter.add(
            2,
            times = 3
        );
    var words =
        "  Hello World  "
            .trim()
            .toLower()
            .replace(" ", "_");
    echo!(total, words);
end
```

## Rules

- Break only what does not fit. A short condition stays on one line.
- Boolean and mathematical expressions: each operand on its line, the operator first. The same for `??` and `|>`.
- Calls, parameter lists, arrays and maps: break after the opening bracket, one item per line, and close on a line of its own at the indentation of the statement.
- Method chains: the object first, then one `.method()` per line.
- Contracts: the word on its line, the condition below it. Keep one condition as one expression: splitting it into several `requires` or `invariant` clauses is a change of the program, not of its layout.
- Generics: break before `of` or inside the argument list. Records and classes: fields like parameters.
- Properties: `get` and `set` on their own lines, indented under the property.
- `defer`, `assert`, `throw`, `return`, `catch`: the keyword, then break inside the expression.
- Ownership and manual memory: keep the words below together; break inside the parentheses after them.
- Comments may stand between continued lines. Wrap a long comment into several comment lines.
- Document declarations with `///` ([documentation comments](DOCUMENTATION-COMMENTS.md)); keep `//` for notes
  about the code inside.
- Never change a string to fit. A long string may be built with `+`, but only if you accept that it is built when the program runs; a `"""` string keeps its line breaks as part of its value.

## Long names and other unbreakable words

A name, a number, an operator or a string is never split. Break around it so that it starts a continuation
line. If it is still longer than the target, leave it: the line overflows, and an editor may wrap it on screen.
Names are never shortened or renamed by a tool, and there is no limit on their length from this guide.

## What must stay on one line

| Keep together | If split |
| --- | --- |
| `else if` | a new `if` inside `else`: allowed, but it needs its own `end` |
| `throws FirstError` | the name is read as the body: an error. Later names may follow on new lines, after a `,` |
| `move name` | `move` is read as a name: an error |
| `borrow name` | the same |
| `borrow mut name` | the same |
| `borrow name as view` | the block form is not recognized: an error |
| `owned Buffer` | `owned` is read as a name: an error |

An `if` written on the line after `else` is not an error when that is what you mean: it is a nested `if` with
its own `end`, and the outer `if` needs another one. It is an error only when the second `end` is missing, as
happens when a chain was split by accident. Each of the other rows is a compile error when split.

## Where a statement ends

A `;` may be left out at the end of a line ([optional semicolons](OPTIONAL-SEMICOLONS.md)). The next line
still goes on with the statement when it can: a line starting with an operator, `.`, `?.`, `(` or `[` continues the
one above. End the line above with `;` when a new statement starts with a bracket or `-`.

```nawa fragment
var value = 100
    - 20              // 80: one statement
var other = items
    [2]               // indexing
```

## At the REPL

The REPL runs an input as soon as it is complete, so `total = a` runs before you type `+ b`. Open a
parenthesis, or end the line with the operator. It also waits inside a block, a `"""` string and a block comment.
An empty line gives an unfinished input up.

## Not this way

```nawa fragment
// Hard to read: the operator hides at the end, the items share lines
var total = mass * acceleration + pressure * area -
        friction * velocity + external(first,
  second);

// Instead
var total =
    mass * acceleration
    + pressure * area
    - friction * velocity
    + external(
        first,
        second
    );
```
