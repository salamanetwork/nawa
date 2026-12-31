# RFC: source locations and precise diagnostics

[English](SOURCE-LOCATIONS-RFC.md) | [العربية](../ar/SOURCE-LOCATIONS-RFC.md)

**Status: accepted for the milestone "Source infrastructure and precise diagnostics" and implemented
as described here.** What is implemented, and what is not, is in [Source locations](SOURCE-LOCATIONS.md).

## The model

| Entity | In the compiler |
| --- | --- |
| File identity | a number; a line number carries it: `file * 1,000,000 + line` (as before) |
| Source position | that line and a column, packed in one `Int`: `line * 1,000,000 + column` |
| Source span | `from` and `to`, half-open: `to` is the column after the last character |
| Source map | the paths by file number; `selfhost/Source.nw` turns positions into offsets |

- Lines and columns count from 1. A column counts **Unicode code points**; a tab is one.
- A span is valid when `from <= to` in one file. An empty span (`from == to`) marks a place, such as
  the end of a file.
- Byte offsets and UTF-16 positions are **worked out** from a position and the file's text, when a tool
  asks. Display columns (wide and combining characters) are not computed.
- A UTF-8 byte order mark is not part of line 1. The `\r` of CRLF is not part of a line.

## Where positions are kept

The tree does not grow. Every expression already has a number (`Expr.id`); positions are kept beside
the tree, by that number: where it starts, where it ends, and its *focus* (the operator, the `(` of a
call, the name after a dot), which is the line a report at run time names.

Tokens carry their end as well as their start. Comments and spaces are kept only when a tool asks for
them.

## Provenance

| Expression | Position it has |
| --- | --- |
| Written in the program | its own |
| Argument put into a macro's body | where the argument is written |
| Copied from a macro's body | none: the statement of the call, with a note naming the macro |
| Copy of a generic function or class | where the generic is written |
| Made by the compiler | none: the statement it was made for |

A position is used only when it lies in the file of the statement being checked. Its limits are validated
(see [Source locations](SOURCE-LOCATIONS.md)): no place beyond column 999,999, errors beyond 999,999
lines or 4,000 files.
No position is ever made up.

## Diagnostics

A mistake found by the checker belongs to the innermost expression being checked. It carries a kind
(where code needs to tell mistakes apart), and the report underlines the expression, over several
lines when it has several. No public protocol is defined.

## Run time and NIR

Each instruction of a NIR module already has a line. It gets the line of the expression it came from
instead of the line of its statement. **The format does not change**, old modules run as before, and
`--no-source` keeps its meaning.

Columns at run time need a new, optional record in the module (a version 6 that still reads version 5)
and the same table in built programs. That is **not** part of this milestone and needs its own approval.

## The legacy front end

Stage 0 (`--legacy-front`) is not changed: it reports lines, and columns for syntax errors. The two
front ends must say the same mistake at the same line; how precisely they point may differ.

## Alternatives considered

| Alternative | Why not |
| --- | --- |
| Byte offsets as the stored form | every report, the line of every instruction and every message of the compiler use line numbers that already name the file; offsets would be converted back each time |
| Position fields in `Expr` and `Stmt` | every construction and copy of a node changes, and every pass pays for them |
| Columns in NIR now | a new module version, for reports at run time only |
| A second lexer for tools | two lexers to keep alike |

## Cost

Three integers per expression, two more per token, and one `try` around the checking of each
expression. Front-end time, peak memory and module size are measured before and after
([measurements](SOURCE-LOCATIONS.md#cost)).
