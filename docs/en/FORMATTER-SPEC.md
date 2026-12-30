# NAWA formatter: initial specification

[English](../en/FORMATTER-SPEC.md) | [العربية](../ar/FORMATTER-SPEC.md)

**Status: proposed. No formatter exists.** It belongs to the separate NAWA Tools track, not to the compiler.
`nawa fmt` is **not** a command today.

## Proposed interface

```text
nawa fmt source.nw
nawa fmt --check source.nw
nawa fmt --line-length 125 source.nw
```

## Requirements

- Layout follows the [style guide](NAWA-STYLE-GUIDE.md); line length (default 125) and indentation are settings; leading or trailing operators may be chosen.
- It works on the syntax tree and tokens, not on patterns of text.
- It keeps every comment, every literal and every name exactly.
- It never splits `else if`, `throws` from its first name, or the words of ownership, and adds `;` where a new line would join two statements.
- **Safety check:** the formatted file must give the same module as the original, line numbers apart; otherwise nothing is written.
- Formatting twice changes nothing more.
- One file or a whole project; `--check` only reports.
- Unicode aware: length in code points, BOM and CRLF or LF kept as found.
- Usable from any editor, and by a language server for document formatting.

## What the compiler lacks for it

The token stream drops comments and keeps only where a token starts. A formatter needs comments and end
positions, in its own front part or as an addition to the lexer that a later proposal would describe.

## Editors

Three different things: changing the source (formatting), wrapping on screen only (soft wrap), and the column
they aim at (125 by default). Soft wrap never puts a newline into a file or into a word.
