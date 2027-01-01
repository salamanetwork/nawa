# Changelog

[English](CHANGELOG.md) | [العربية](CHANGELOG.ar.md)

The version in `Cargo.toml` is 0.5.0. Work after the `v0.5.0` tag is listed under Unreleased.

## Unreleased

### Operators
- `operator + - * / %`, unary `-` and `operator compare` for classes and records.
- `extend` works for `Int`, `Bool`, classes, records and structs (TYPE-EXTENSIONS.md).

### Visibility
- `module function`: a constructor or static function that only its own file may call.

### Collections
- `getOr`, `getOrNull`, `tryGet` and `removeAtOrNull` on arrays; `getOr` and `getOrNull` on
  `ReadOnlyArray`.

### Generics
- Static members of a generic class: `Box of Int.make()`.
- Generic interfaces and parents, generic type aliases.
- A constructor takes its types from the written type of the place.
- Code of a generic class may read private members of its other instantiations.
- `Equatable` and `Hashable` constraints. Front end written in Nawa.

### Numbers
- Exponents in `Float` literals (`1.5e10`); a literal out of range is refused.
- `-9223372036854775808` and `UnsignedInteger64` literals up to `18446744073709551615`.
- `Math`: trigonometry, `isNaN` / `isInfinite` / `isFinite`, and `checked` arithmetic.
- `Float(text)` reads back `inf`, `-inf` and `NaN`, and now gives `null` for text too small to be told
  from 0 (it gave `0.0`).
- A `;` after a contract clause is accepted.

### Function values
- `object.method` and `Class.method` are values.
- `function throws(A) as R`: function values that may fail, with `try` and `throws` as usual.
- A property that holds a function can be called: `object.name(x)`.
- A block lambda with no `as` takes its return type from the receiving place or its first `return`;
  `=> value` is accepted where `T?` is expected. Front end written in Nawa:
  [Callbacks](docs/en/CALLBACKS.md).

### C callbacks (FFI Phase 3)
- `external function(...) as T` is a C function pointer; `context` carries the `void*`. Built programs
  give NAWA closures and top-level functions to C for the time of a call, and call C function pointers:
  [FFI Phase 3](docs/en/FFI-CALLBACKS-RFC.md).

### Experimental modules and distribution
- `--module-path <folder>` compiles `Nawa.X` from `<folder>/Nawa/X.nw`, only when asked:
  [Experimental modules](docs/en/MODULE-PATH.md).
- Distributions hold `BUILD-INFO.txt` and `SHA256SUMS`.

### Function values (callbacks)
- A function value may change a variable also when the same name is used elsewhere in the function.
- A local name wins over a generic function of the same name.
- An untyped lambda may be written before the argument that fixes a generic type.
- What works and what does not: [Callbacks](docs/en/CALLBACKS.md).

### Library modules (review fixes)
- `private` now holds in `Nawa.*` modules too, and a program's declaration no longer takes the place of a
  module's private one.
- Constants, `type` names, value enums, interfaces and static fields declared in a library module were dropped
  or left unset; they work now.
- Reading `map[key]` when the values may be null was refused on the VM by both front ends.
- `ReadOnlyMap.copy()` left out entries whose value is null.

### Read-only views
- `import Nawa.ReadOnly;`: `ReadOnlyArray`, `ReadOnlyMap`, `ReadOnlySet`, views without copying and without
  changing operations ([rules](docs/en/READ-ONLY.md)).

### Private declarations
- `private` before a function, class, interface, record, struct, enum, constant or type at the top of a file
  keeps its name in that file ([rules](docs/en/VISIBILITY.md)). A public signature may not mention a private
  type. The legacy front end refuses the word. Programs without it are unchanged.

### Text blocks
- `\u{...}` works inside `"""` blocks. A `${` made by it is text, not code. Mistakes in escapes there now
  give their column.

### Reports and studies (nothing implemented)
- [Compiler and runtime work found by Regex](docs/en/CRW-REPORT.md); proposals for
  [encapsulation](docs/en/ENCAPSULATION-RFC.md) and [immutability](docs/en/IMMUTABILITY-RFC.md); the
  [NUCA roadmap](docs/en/NUCA-ROADMAP.md).

### Fixed
- Built programs that reached `Memory.limit` while adding to a new array, list or map could free it while it
  was being filled ("internal error: dead object"). Present before this release's other changes.
- The legacy front end: `a ?? b` with a call on the right gave a wrong value in built programs, and
  `assert x == null;` did not run.
- A failing `assert null == x` named the two sides the wrong way round.
- Built programs: `assert 0 == x` passed when `x` was null.
- `a ?? b` with a `b` that may be null and is not a variable (a call, an element, a `match`): the result
  lost its "may be null". Built programs saw a value where there was none; some programs did not build.
- `assert x == null;` did not build ("not yet: this expression null").
- On the VM, a program that kept a large array and made many small objects spent most of its time
  collecting garbage (quadratic). Collections now also wait for new memory; peak memory may be higher.
- A `${` made by escapes (`"\u{24}{x}"`) was read as code; it is text.

### Documentation comments and metadata
- `///` and `/** */` document the declaration that follows ([rules](docs/en/DOCUMENTATION-COMMENTS.md)). They
  remain comments: programs are unchanged.
- `nawa selfhost/docs.nw file.nw` writes the documentation of a file as JSON, version 1
  ([format](docs/en/DOCUMENTATION-METADATA.md)).

### Documentation and publishing
- The Arabic documents are in Modern Standard Arabic; the Arabic book is set in Noto Naskh Arabic.
- A [publishing policy](docs/en/PUBLISHING.md).

### FFI Phase 2: review closure
- Fixed: the C header could declare one parameter name twice, or hide a record with a parameter or a
  field. Such parameters are now written `argumentN`.
- Fixed: symbols and names such as `INT32_MAX`, `SIZE_MAX`, `strcpy`, `read` or `a__b` were accepted and
  gave a header that does not compile, or a function that replaced a real one. They are refused.
- `nawa setup` also writes `host.args`, the arguments a C host links with.
- The legacy front end says why it refuses `@export`.

### FFI Phase 2: libraries for C (experimental)
- `@export` and `@export("c_name")`; `nawa build` with `--emit-object`, `--emit-header`, `--shared`,
  `--library-name`, and the same in `nawac` ([reference](docs/en/EXPORTS-RFC.md),
  [example](examples/clibrary/README.md)).
- `<lib>_init` and `<lib>_shutdown`; one owner thread; no reentrancy, second init or unloading.
- A fatal NAWA error ends the host process.
- A runtime that the object was not made for no longer links.

### FFI Phase 1: closure
- Fixed: a `ForeignSlice` of no elements could be made on a block of `Memory.allocate`, and its pointer
  freed the block. Such a range is refused, and `f.pointer()` and `f.at(i)` check the address again.
- Fixed: the padding of an owned buffer was taken for foreign memory, and the text conversions of
  `Nawa.FFI` read an owned buffer through a pointer C had kept. Both are refused.
- `FFI.textFromForeignUtf8`: a `String` from a `ForeignSlice of Byte`, U+0000 included.

### FFI Phase 1
- `Nawa.FFI`: UTF-8 and UTF-16 conversions both ways, `FfiError`, and `FFI.slice of T` giving a
  `ForeignSlice of T` for memory that C owns ([Systems](docs/en/SYSTEMS.md)).
- `view.pointer()` of a `MutableView` as a direct argument of an `external` function. `OwnedBuffer`
  storage is now aligned for every item type.
- Fixed: a C `char` argument or result is sign-extended; a `Char` from C or native memory is validated;
  clearer messages for a duplicate `external` and a missing `import Nawa.Types.*`.
- Compatibility: a program that relied on an invalid `Char`, or on `AnsiCharacter` arriving in C as
  0 to 255, behaves differently.

### FFI Phase 1: design
- Audit, RFC for C strings and buffers, initial C ABI specification and plan
  ([RFC](docs/en/FFI-RFC.md)). Proposed; no behaviour changed. Known defects are listed in
  [Systems](docs/en/SYSTEMS.md).

### Source infrastructure and precise diagnostics
- Reports underline the expression that is wrong, over several lines when it has several, with `note:`
  lines for an unclosed bracket, an earlier move and a macro's copy
  ([Source locations](docs/en/SOURCE-LOCATIONS.md)).
- At run time the line is that of the operator, call or index that failed, not of its statement.
- REPL: multi-line strings and comments are kept as typed; `:cancel`; the end of the input reports what
  is missing; a comment alone runs nothing.
- `selfhost/Source.nw` gives byte offsets and UTF-16 columns. NIR is unchanged.
- Review closure: a line longer than 999,999 columns could be reported on a wrong line; now such places
  have no column. More than 999,999 lines or 4,000 files is an error. `SourceMap` refuses positions outside
  the text. In the REPL, `::cancel` inside a string is the text `:cancel`.

### Source readability and multiline validation
- [Style guide](docs/en/NAWA-STYLE-GUIDE.md): 125 characters by default, not enforced by the compiler.
  A [formatter](docs/en/FORMATTER-SPEC.md) is specified, not built.
- The REPL asks for the next line inside an unclosed block comment or `"""` string.
- Clearer reports when `move`, `borrow`, `owned Buffer` or `throws` is split over lines, and for
  `spawn` of a call that can throw.

### Distribution notices
- Distribution packages carry `THIRD-PARTY-NOTICES.txt` and the Rust toolchain's page, made from the
  build (`tools/notices.py`).

### Memory integration (phase 6 of the ownership series)
- `tests/memory` runs the memory models together on the VM and native, checked and under GC stress,
  and with the distributed programs. No change of behaviour.
- The story chapters and the AI hand-off have English counterparts.
- Documented: the compatibility matrix, what a compiled program's licenses are, DCO for contributions.

### License
- The project is licensed `MIT OR Apache-2.0` (`LICENSE-MIT`, `LICENSE-APACHE`); a distribution
  carries both files.

### Ownership, phase 5
- Under `--check-memory` a buffer moved while borrowed is reported, and the VM reports leaked
  buffers as built programs do. `tests/faults.rs` checks these reports from end to end.
- A buffer may be moved inside `if`, `match`, loops and `try`; a use where it may be gone is refused.
- An owner may be given a new buffer: `b = owned Buffer of T(n)`, `b = move c`, `b = make()`.
- `--check-memory` also checks owned buffers: old handles, double release, borrow conflicts, leaks.

### Fixed
- A `borrow` block inside a macro: the view's name was not renamed, so an argument of the macro
  that used a variable of the same name read the view instead. It is renamed now, and the macro
  body may use it.
- `defer`, and so an `OwnedBuffer`, in a constructor no longer stops the compilation.
- A function value may own buffers that it declares itself; only capturing one from outside is
  refused.

### Documentation
- The historical documents have English counterparts and are marked as archived; the book is built
  in English and in Arabic from the current documents.
- English is the canonical documentation, with a complete Arabic companion; new index, getting
  started, reference, command line, architecture, testing, glossary and contributor documents.
- Documentation checker (`tools/check_docs.py`).
- The guide, semantics and NIR documents moved to `docs/ar/` with English versions in `docs/en/`.

### Language
- Ownership: `OwnedBuffer`, `move`, `take`; `View`, `MutableView`, `borrow`, `borrow mut` and a
  lexical borrow checker.
- `let`, `immut`, `auto`, `mut`, `Unknown`; `by reference` parameters; optional semicolons;
  warnings and attributes; experimental `extend function`.
- Rectangular arrays, `Array with depth`, element factories, metadata and `reshape`; compact storage.
- Systems features: `native record`, pointers, slices, manual memory, `unsafe`, C FFI.

### Compiler and tools
- The front end written in NAWA became the default; the Rust one is Stage 0 (`--legacy-front`).
- NIR module format (version 5), REPL on the new front end, distribution without Rust or LLVM.

### Fixed
- Owned buffers could leak through `Any`, methods, lambdas and pass-through of `take`.
- Ownership followed names instead of declarations in shadowed scopes.
- A failed test or REPL input did not release its buffers.

## 0.5.0 (28 December 2026)
Array functions written in NAWA, generic methods in `extend`, `for key, value`, `type` aliases,
`--help` and `--version`, and the features that led to the native build.

## 0.4.0, 0.3.0, 0.2.0, 0.1.0 (27 December 2026)
First releases: the interpreter and VM, then conversions, null safety, classes and contracts, and the
0.4 additions. Details are in the Git history.
