# Documentation metadata

[English](DOCUMENTATION-METADATA.md) | [العربية](../ar/DOCUMENTATION-METADATA.md)

A developer command reads one file and writes what its [documentation comments](DOCUMENTATION-COMMENTS.md)
document, as JSON. It is opt-in: running and building programs never do any of this.

```text
nawa selfhost/docs.nw file.nw
nawa selfhost/docs.nw --validate file.nw
```

It exits with 1 when the file cannot be read or parsed, and 2 for wrong arguments. The file is parsed
alone: imports are not followed and types are not checked.

## Format, version 1

| Key | Meaning |
| --- | --- |
| `format` | `"nawa-doc-metadata"` |
| `version` | `1`; it goes up when a reader could break |
| `file` | the path as given |
| `declarations` | every declaration, documented or not, in the order written |
| `orphans` | comments that document nothing: `reason` (`trailing`, `detached`), `raw`, `range` |
| `warnings` | only with `--validate`: `declaration`, `message` |

A declaration has:

| Key | Meaning |
| --- | --- |
| `id` | kind and qualified name; a repeated one gets `#2`, `#3` ... |
| `kind` | `function`, `method`, `constructor`, `class`, `interface`, `record`, `struct`, `native record`, `enum`, `enum member`, `enum case`, `extension`, `property`, `field`, `static field`, `constant`, `type`, `macro`, `test`, `external function`, `native function` |
| `name`, `qualifiedName`, `owner` | `owner` is the class, record, enum, interface or extended type, or empty |
| `visibility` | `public`, `private` or `protected` for members; `private` for a [private declaration](VISIBILITY.md) at the top of a file, otherwise empty there |
| `signature` | the header as written, without attributes and comments, spaces made one |
| `source` | range from the first token (attributes included) to the end of the header |
| `doc` | `null`, or the object below |

`doc`: `style` (`line` or `block`), `raw` (the comment as written, lines joined with `\n`), `text`
(without the comment marks), `brief`, `detailed`, `params` (`name`, `description`), `returns`, `tags`
(all of them in order: `name`, `text`) and `range`.

A range is `{"start": place, "end": place}`, half open. A place has `line` and `column` (from 1, columns in
characters), `utf16Column` (from 1) and `byte` (offset in the file, from 0), as
[`SourceMap`](SOURCE-LOCATIONS.md) counts them. With CRLF line endings only `byte` differs.

There are no numbers of the compiler's expressions in the output; do not expect `id` to stay the same
when a declaration is renamed.

## Contract for tools

The intended readers of this format are a language server (Nawa LSP), an IDE, Nawa Documents, documentation
generators for the standard library and, later, for packages. None of them exists yet.

| A tool may rely on | Detail |
| --- | --- |
| Source ranges | `source` and `doc.range`, half open; `utf16Column` is the column a language server uses |
| Declaration identity | `id` (kind and qualified name) within one file and one version of it; it is not stable across renames or files |
| Visibility | a private declaration is listed with `"visibility": "private"`. Documentation for users of a module must leave it out; an editor inside the file may show it |
| Reading | `version` first; unknown keys must be ignored. A change that could break a reader raises `version` |
| Tags | text only. They are never run, and they are not attributes or contracts |

A tool that shows what a module offers takes the declarations whose `visibility` is not `private`, and for
members those that are `public` (and `protected`, for subclasses).

## Source metadata and runtime metadata

This is **source-level** metadata only. Nothing about documentation is stored in NIR (still version 5),
in modules or in executables, with or without `--no-source`, and there is no reflection API. Adding
runtime metadata would need its own design document first.

## How it is made

`Lexer.keep()` marks the comment pieces `doc` and `docblock`; `Parser.note()` records where each
declaration's header is; `selfhost/DocComments.nw` puts the two together. There is no second lexer or
parser, and the syntax tree did not grow.

## Cost, measured

On Linux, 2 processors, against the commit before:

| Measure | Result |
| --- | --- |
| Generated LLVM IR of `selfhost/nawac.nw` | identical |
| Front end time and peak memory, same program | no difference beyond noise (about 12-14 s, 320 MB) |
| Lexing and parsing a 10,252-line file on the VM | no difference beyond noise (1.7 s, 3.9 s) |
| Extracting that file (650 declarations, 342 documented) on the VM | 6.7 s |
| Size of the compiler front end | +16,776 bytes (0.15%) |
| Size of built programs | unchanged (same IR) |

## Limits

One file at a time; no links between declarations, no HTML, no language server, no package manager.
