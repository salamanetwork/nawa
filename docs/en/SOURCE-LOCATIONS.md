# Source locations and diagnostics

[English](SOURCE-LOCATIONS.md) | [العربية](../ar/SOURCE-LOCATIONS.md)

How the front end written in Nawa knows where things are, and what a report shows. The design and the
alternatives are in the [RFC](SOURCE-LOCATIONS-RFC.md). The legacy front end (`--legacy-front`) is not
changed: it reports lines, and columns for syntax errors.

## Conventions

| What | Convention |
| --- | --- |
| Line | from 1; inside the compiler it also names the file: `file * 1,000,000 + line` |
| Column | from 1, in **Unicode code points**; a tab is one; a combining mark is one of its own |
| Position | `line * 1,000,000 + column` in one `Int` |
| Span | half-open: `from` is the first character, `to` the column after the last |
| Byte order mark, `\r` of CRLF | take no column |

Byte offsets and UTF-16 columns are worked out from a position and the file's text by
`selfhost/Source.nw` (`SourceMap.byteOffset`, `SourceMap.utf16Column`). Byte offsets are those of the file
on disk, with its mark and `\r`. A Language Server Protocol position is `(line - 1, utf16Column - 1)`.
Display columns (wide characters, how a terminal draws Arabic) are not computed, so an underline may look
shifted on screen while the reported column is right.

## What keeps a position

- **Tokens:** start and end. After `Lexer.keep()`, `Lexer.pieces` lists every stretch of the text in
  order: tokens, spaces, new lines, comments and the byte order mark, with nothing left out.
- **Expressions:** start, end and *focus* (the operator, the `(` of a call, the `[` of an index, the
  name after a dot), kept beside the tree by the expression's number.
- **Statements and declarations:** their line, as before. **Type names have no span of their own**, so a
  mistake in a type annotation is reported on its statement.

## Provenance

| Expression | Where it is reported |
| --- | --- |
| Written in the program | its own range |
| Argument put into a macro's body | where the argument is written |
| Copied from a program's macro | the statement of the call, with `(in the copy of macro 'name!')` |
| Inside a generic function or class | where the generic is written |
| Made by the compiler | the statement it was made for |

A position is used only when it lies in the file of the statement being checked. None is made up.

## What a report looks like

```
p.nw:8:11: error: 'nothing' is not declared
  |
8 |         + nothing);
  |           ^^^^^^^
```

- `^` marks an exact range; `~` marks a whole statement when no narrower range is known. A range over
  several lines is underlined on each, up to six.
- `note:` lines point at a related place: the `(` or `[` that was not closed, or where an owned buffer
  was moved.
- At the end of a file the report points after the last line.

Precise ranges cover: undeclared names, type mismatches in expressions, arguments, conditions, contracts,
`assert`, `when`, `case`, indexes, slices and steps; uses of a moved buffer; syntax errors.
Borrow conflicts and other statement-level mistakes show the line. Each front end reports the same
mistake on the same line; `tests/front.rs` compares messages and lines, not columns or notes.

The kinds that code must tell apart (today: an unhandled error of a call) travel as `CheckError.code`,
not as words of the message. There is no stable protocol for tools: see
[Tooling integration](TOOLING-INTEGRATION.md).

## Run time and NIR

An instruction of a module now carries the line of the operator, call or index it came from, so a
division written over three lines reports the line of its `/`. **The NIR format is unchanged**, old
modules load and run as before, and `--no-source` still leaves the text out. Columns at run time are
taken from the message where they can be, as before; keeping them in the module would need a new
version and is not done.

## REPL

Lines are kept as typed (only the line ending is removed). Inside an open `"""` string or `/*` comment,
empty lines and trailing spaces are part of the text. Elsewhere an empty line gives an unfinished input
up, `:cancel` alone on a line drops it (so that exact line cannot be typed into a string), and the end of
the input reports what is missing.

## Cost

Measured on 2026-12-31 on a 2-core Linux machine, 9 alternating runs of the front end before (14b7865)
and after, on the same sources; median, with the range.

| Case | Before | After |
| --- | --- | --- |
| Lex and parse `Parser.nw` | 0.08 s (0.07–0.16), 24.9 MB | 0.08 s (0.07–0.10), 26.2 MB |
| Front end, `examples/everything.nw` | 0.36 s (0.34–0.53), 27.7 MB | 0.40 s (0.32–0.73), 27.5 MB |
| Front end compiling itself | 7.09 s (5.67–8.67), 171 MB | 6.39 s (5.80–7.74), 187 MB |
| Module size, both programs | 333,103 and 4,881,427 | the same |
| Native program of `everything.nw` | 6,127,208 bytes | the same |
| `nawa-front` itself | 10,864,200 bytes | 10,935,520 bytes (+0.7%) |

Time differences are within the noise; no speed gain or loss is claimed. **Peak memory grows by about 16 MB
(9%) when the compiler compiles itself**, for three integers per expression and two per token. A more
compact table (positions only where a report can use them) is possible and was not done.
