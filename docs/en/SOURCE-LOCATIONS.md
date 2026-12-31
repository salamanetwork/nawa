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

## Limits

| What | Valid | Beyond it |
| --- | --- | --- |
| Line in a file | 1 to 999,999 | error: `a file may have at most 999999 lines` |
| Column | 1 to 999,999 | **no place**: the report names the line, without an exact column or range |
| Source files of a program | 4,000 (numbers 0 to 3999) | error: `a program may have at most 4000 source files` |
| Numbers 4000 to 4099 and 4100 to 4102 | the standard library; text the compiler writes | not for user files |

`0` is "no place" (lines and columns start at 1). A stretch is kept only when both its ends have a place.
The largest position is about 4.2 × 10^15, inside a signed 64-bit `Int`. The checks are in two places:
`placeOf` (Token.nw) for columns, the lexer for lines, plus the loader for files. Both front ends refuse
too many lines and files. In the end of a half-open range, the column just after a line's last character
is its end; at the end of a file the report points just after the last line.

## Source text as the compiler sees it

- The loader of the front end in Nawa removes **every** U+000D before lexing, also inside a string
  literal written with a raw one (write `\r` to have it). This is an existing rule and is kept.
  The legacy front end keeps a raw U+000D inside a string, so the two differ there.
- One or more U+FEFF at the very start of a file are not text and take no column. Anywhere else U+FEFF
  is a character: a column outside a string, and part of the string inside one.
- A U+000D alone does not start a new line.

## SourceMap

`SourceMap` works on the file as it is on disk and returns a position that is in the text or throws
`PositionError`. Lines run from 1 to the number of `\n` plus 1 (so a final new line gives one more, empty
line, and an empty text has line 1). Columns run from 1 to the line's length plus 1. It never gives a
place on another line. `indexOf(line, column, true)` is the end of a half-open range: just after the
character before the column.

Byte offsets and UTF-16 columns are worked out from a position and the file's text by
`selfhost/Source.nw` (`SourceMap.byteOffset`, `SourceMap.utf16Column`). Byte offsets are those of the file
on disk, with its mark and `\r`. A Language Server Protocol position is `(line - 1, utf16Column - 1)`.
Display columns (wide characters, how a terminal draws Arabic) are not computed, so an underline may look
shifted on screen while the reported column is right.

## What keeps a position

- **Tokens:** start and end. After `Lexer.keep()`, `Lexer.pieces` lists every stretch of the text in
  order: tokens, spaces, new lines, comments and the byte order mark, with nothing left out. Documentation comments are marked `doc`
  (`///`) and `docblock` (`/**`); see [Documentation comments](DOCUMENTATION-COMMENTS.md).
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
version and is not done: **NIR stays at version 5**. Ranges of instructions, source maps, variable
locations, debugger support, macro and generic provenance, and stripping and validating such metadata are
left to a future RFC on debug information.

## REPL

Lines are kept as typed (only the line ending is removed). Inside an open `"""` string or `/*` comment,
empty lines and trailing spaces are part of the text. Elsewhere an empty line gives an unfinished input
up. `:cancel` alone on a line drops an unfinished input; inside a string or comment, `::cancel` is the text
`:cancel` (one colon is taken off, so `:::cancel` is `::cancel`). The end of the input reports what is
missing.

## Cost

Measured on 2026-12-31 on a 2-core Linux machine at commit f0195a4, against 14b7865 (before source
locations), same build settings and the same sources; 9 alternating runs, median with the range.

| Case | Before | After |
| --- | --- | --- |
| Lex and parse `Parser.nw` | 0.09 s (0.08–0.42), 24.6 MB | 0.09 s (0.08–0.10), 26.1 MB |
| Front end, `examples/everything.nw` | 0.46 s (0.43–0.48), 27.7 MB | 0.45 s (0.43–0.48), 27.4 MB |
| Front end compiling itself | 8.52 s (7.95–10.25), 170.9 MB | 8.44 s (7.43–9.91), 186.7 MB |
| Module size, both programs | 333,103 and 4,881,427 bytes | the same |
| Native program of `everything.nw` | 6,127,208 bytes | the same |
| `nawa-front` itself | 10,864,200 bytes | 10,943,840 bytes (+0.7%) |

What a tool pays on top of ordinary lexing, 20 rounds on `Lower.nw` (3,892 lines, 165 kB) in one native
program: tokens only 1.66–1.83 s (two sets of runs); with `Lexer.keep()` 2.48 s (2.21–2.80), and 42 MB
against 28 MB; with `keep()` and a byte offset from `SourceMap` for every token 2.56 s (2.48–2.75). Ordinary
compilation does neither.

Time differences between before and after are within the noise; no speed gain or loss is claimed. **Peak
memory grows by about 16 MB (9%) when the compiler compiles itself.**

The memory increase was accepted for this milestone. A more compact table is a later improvement, to be
looked at again with persistent compiler services, incremental analysis or a language server.
