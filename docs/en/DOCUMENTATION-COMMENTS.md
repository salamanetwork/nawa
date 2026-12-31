# Documentation comments

[English](DOCUMENTATION-COMMENTS.md) | [العربية](../ar/DOCUMENTATION-COMMENTS.md)

A documentation comment describes a declaration for people and tools. It never changes a program: the
compiler skips it like any other comment. What a tool gets from it is in
[Documentation metadata](DOCUMENTATION-METADATA.md).

## The four comment forms

| Form | Meaning |
| --- | --- |
| `// text` | ordinary comment |
| `/* text */` | ordinary block comment |
| `/// text` | documentation line |
| `/** text */` | documentation block |

- `///` is documentation only with exactly three slashes: `////` and longer are decoration.
- `/**` is documentation only when the next character is not `*` or `/`: `/**/` and `/*** ... */` are
  ordinary comments. `/** */` is an empty documentation block.
- A block ends at the first `*/`. Block comments do not nest. A block that is never closed is an error,
  as before.
- Inside a string or an ordinary comment these characters are only text.

The standard library style is `///`.

```nawa
import Nawa.IO;

/// @brief Adds two numbers.
/// @param a: The first one.
/// @param b: The second one.
/// @return Their sum.
function add(a as Int, b as Int) as Int
    return a + b;
end

/** A point on the screen. */
record Point(
    /// Pixels from the left.
    x as Int,
    y as Int
);

function main() as Void
    echo! add(new Point(1, 2).x, 3);
end
```

## What can be documented

Functions (also `external` and `native` ones), methods, constructors, classes, interfaces, records,
structs, native records, enums and their members or cases, `extend` blocks, properties, fields (also the
ones written in the header of a record or class), static fields, constants, type aliases, macros and
tests. Statements, local variables, local functions, parameters and classes written inside an expression
have no documentation of their own; describe a parameter with `@param`.

## Attachment rules

A documentation comment belongs to the declaration that follows it when:

1. only spaces and at most one line break are between them (indentation does not matter);
2. no code is before the comment on its own line.

Consecutive `///` lines are one comment; an empty `///` is a blank line in it. A `/** */` block is taken
alone. Only the nearest comment is taken.

- Attributes: the comment may be before the attributes or between them and the declaration. When there is
  one in both places, the one before the attributes is taken.
- A blank line, an ordinary comment, another declaration or the start or end of a section (`public`,
  `private`, `protected`, `end`) between them stops the attachment.
- A comment after code on the same line is **trailing**. It documents nothing, not the next line either.
- A comment that documents nothing is **orphaned**. It is not an error; the metadata lists it under
  `orphans` with the reason `trailing` or `detached`.

## Text

For `///` the three slashes and one following space are removed. For `/** */` the delimiters are removed;
when every following line starts with `*`, that margin is removed too, otherwise the common indentation
is (so a Markdown list with `*` stays). Markdown, Unicode and Arabic are kept as written. Nothing in a
comment is ever run or evaluated.

## Tags

A line that starts with `@name` begins a tag; the tag's text goes on until the next tag or the end.
Lines between ``` fences are never tags.

`@brief` `@description` `@param` `@return` `@throws` `@errors` `@requires` `@ensures` `@invariant`
`@process` `@effects` `@complexity` `@example` `@see` `@note` `@warning` `@since` `@deprecated` `@author`
`@createdBy`

Any other tag (`@custom`) is kept as written.

- **brief**: the `@brief` tag; without one, the first paragraph of the text.
- **detailed**: the rest of the text, followed by `@description`.
- **params**: write `@param name: Description.` A `@param` without `name:` is kept whole with an empty
  name; no name is guessed. One `@param` that speaks of several parameters is not an error.

Tags are **not** attributes or contracts. `@deprecated` in a comment warns nobody (use the
[`@deprecated` attribute](ATTRIBUTES.md)), and `@requires` in a comment checks nothing (use `requires`,
see [the reference](REFERENCE.md)). A malformed tag never makes compilation fail.

## Writing style for libraries

- Start with `@brief`, one sentence.
- One `@param name: ...` for each parameter, and `@return` when something is returned.
- `@throws` or `@errors` for what can fail, `@effects` for what changes, `@complexity` when it matters.
- Do not repeat the types: the signature already says them.

## Checks

`nawa selfhost/docs.nw --validate file.nw` also warns about a `@param` with no such parameter, one
written twice, a parameter with no `@param name:`, and a second `@return`. Only functions, methods and
constructors are checked for parameters. Warnings never appear unless asked for.

## Limits

- Only the front end written in Nawa extracts documentation; the legacy front end ignores it.
- The fields of a record written inside its header cannot be documented with a trailing comment.
- Comments inside the header of a declaration (between parameters) document nothing, except before the
  fields of a record or class header.
