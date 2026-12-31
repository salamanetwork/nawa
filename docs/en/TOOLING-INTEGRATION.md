# Tooling integration

[English](TOOLING-INTEGRATION.md) | [العربية](../ar/TOOLING-INTEGRATION.md)

What a tool (an editor, a language server, a linter) can use today, independent of any editor. **No
stable API is promised**: the compiler is source code in `selfhost/`, and its classes may change.

## What can be used

| Need | Today |
| --- | --- |
| Report that a file is wrong | run `nawa`; read `path:line:column: error: message` and the `note:` lines |
| Tokens with ranges | `Lexer` and `Token` (`line`, `column`, `to`) |
| Every character (for a formatter) | `Lexer.keep()` then `Lexer.pieces` |
| Byte offsets, UTF-16 columns | `SourceMap` in `selfhost/Source.nw`; throws `PositionError` for a place not in the text |
| Declarations and their documentation | `nawa selfhost/docs.nw file.nw` ([JSON, version 1](DOCUMENTATION-METADATA.md)) |
| Is this input complete? | `nawa-front more <file>`: exit 3 (in code), 4 (in a string or comment) |

`selfhost/positions.nw` is a small example that prints the token and piece ranges of a file. It is a test
driver, not a command of `nawa`.

## Rules for a tool

- Use positions and `SourceMap`; do not read the compiler's side tables or its numbers of expressions,
  which are internal and change between passes.
- The text of a report is for people. Its words may change; do not match on them.
- Columns are code points from 1. Convert for your protocol.

## Missing for a language server (not designed here)

Ranges for type names (declaration headers are in the documentation metadata), more than one mistake per run, a machine-readable report format,
checking a buffer that is not on disk (the REPL's session mode is the nearest), and incremental parsing.
