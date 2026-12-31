# Documentation and publishing policy

[English](PUBLISHING.md) | [العربية](../ar/PUBLISHING.md)

## Languages

- English is the canonical text (`README.md`, `docs/en/`). Every English page has a complete Arabic
  counterpart (`README.ar.md`, `docs/ar/`), not a summary. A change updates both in the same work.
- Arabic is professional Modern Standard Arabic, with no dialect. Established technical terms stay in
  English (Ownership, Borrow Checker, Runtime, Garbage Collection, Backend, Virtual Machine, FFI, LLVM IR,
  Native Compilation).
- Code, identifiers, API names, commands, diagnostics and file names are never translated or altered.
- Comments in source code, commit messages and release notes are in English.

`tools/check_docs.py` checks the pairs, the links and the runnable examples; CI runs it.

## The books

`python3 docs/ar/build-pdf.py` makes `docs/en/Nawa-book.pdf` and `docs/ar/Nawa-book.pdf` from the Markdown
sources. Edit the sources, never a PDF. The script needs Python with `markdown`, Google Chrome or Chromium,
and `mmdc` (Mermaid). None of them is needed to build or use the compiler. No new mandatory dependency is
added without the owner's approval.

Arabic text is set in Noto Naskh Arabic from [`docs/ar/fonts/`](../ar/fonts/README.md). Fonts are embedded
and subsetted. Code is left to right in a monospaced font. Text is never reversed by hand or turned into
pictures, so it stays searchable and copyable.

## Before publishing a book

Rebuild both, run `pdffonts` (every font embedded, the Naskh font present) and look at the rendered pages,
in particular tables, lists, diagrams and lines that mix Arabic with code.

A build is reproducible in content, not byte for byte: Chrome writes the creation time into the file, and
page breaks can differ between Chrome versions.
