# Experimental modules (`--module-path`)

[English](MODULE-PATH.md) | [العربية](../ar/MODULE-PATH.md)

A module that is not yet part of the official library can be compiled under its future name,
without being registered in the compiler. The test is `tests/module_path.rs`.

```text
nawa --module-path ../nawa-stdlib/lib program.nw
nawa --module-path ../nawa-stdlib/lib test program.nw
nawa build --module-path ../nawa-stdlib/lib program.nw -o program
nawa --module-path ../nawa-stdlib/lib repl
```

```nawa fragment
import Nawa.Regex;   // <folder>/Nawa/Regex.nw
```

## Rules

- **Only when asked.** Without the option, `import Nawa.Regex;` is an unknown module. The
  environment variable `NAWA_MODULE_PATH`, which `nawa` uses to tell its front end, is cleared when
  the option is not given.
- The option comes before the program's file. With `build` it may be anywhere. Words after the file
  belong to the program.
- `<folder>/Nawa/X.nw` is the module `Nawa.X`. The option may be repeated.
- **Official names win, out loud.** A file with the name of an official module is not read, and a
  note says so.
- **No hidden choice.** A module that is in two folders is an error. The order of the options never
  decides. The same folder written twice is one folder.
- A module of a module path may import `Nawa` modules only (official or experimental), not the
  program's files. Modules may import each other; each is read once.
- `private` means what it means in any file. An experimental module gets none of the official
  library's privileges (no compiler natives).
- A name declared both by the program and by an experimental module is an error. This differs from
  newer official modules, where the program's own name wins.
- Reports name the real file and line.
- Module names are identifiers joined by dots, so an import cannot name a path outside the folder.
  Symbolic links inside a folder are followed: give only folders that you trust.
- The front end in Rust (`--legacy-front`) refuses the option.

## What this is not

Nothing is installed or published, and an experimental module is not stable. Moving one into
`lib/Nawa` is a separate, reviewed step.

## For library development

Use the compiler and the `lib/Nawa` folder of one and the same build (see `BUILD-INFO.txt` in a
distribution). The handoff notes are in [Stdlib handoff](STDLIB-HANDOFF.md).
