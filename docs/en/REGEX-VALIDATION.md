# Validating private declarations and read-only views against Regex

[English](REGEX-VALIDATION.md) | [العربية](../ar/REGEX-VALIDATION.md)

This report is for the standard library track. It records an experiment on the frozen Regex library
(`nawa-stdlib` commit `b464871a4636d24b565e1d1731e319741a162210`), run on a scratch copy with the
local-module method (`import Regex;`). The library repository was not changed, and `Nawa.Regex` is
not registered in the Core.

With the same compiler, the unchanged library passed all 64 programs on the VM and native, and all 34
contract violations stopped the program.

## Making the internals private

Every `RegexCore*` and `RegexUnicodeData` declaration was marked `private`, then the compiler's
signature-leak errors decided which ones had to stay public.

- 81 declarations became private (7 classes and 74 constants).
- 9 classes had to stay public, because they appear in the public signatures of other public or
  internal classes, starting with the constructors of `RegexGroup` and `RegexIterator`:
  `RegexCoreSubject`, `RegexCoreBudget`, `RegexCoreProgram`, `RegexCoreClass`, `RegexCoreSet`,
  `RegexCoreGraphemes`, `RegexCoreScripts`, `RegexCoreParser` and `RegexCoreNode`.
- With the private version, 62 of 64 programs ran on the VM and native. The two that failed
  (`tests/regex.nw` and the `RegexIterator` example) use `RegexCoreCompiler` directly. The four
  contract tests also failed to compile, for the same reason: they are white-box tests.

So `private` works for the constants and helpers, but adopting it needs the white-box tests to move
inside the module (or to test through the public API).

## Defensive copies

No defensive copy can be removed safely today.

- `RegexMatch` copies `bounds`, `names` and `nameGroups` in its constructor. The constructor is
  public, so the caller may keep the arrays and change them later.
- A read-only view does not help: it does not own the collection, so the owner can still change it.
- `bytes()` and `getGroupNames()` build new arrays; they do not expose stored ones.

As a measurement only, sharing `names` and `nameGroups` instead of copying them saved about 5%
(0.350 s to 0.334 s, 60,000 searches with three named groups, native build, best of 7). This was not
adopted.

## What would help

A constructor that only its own module may call. Then the 9 classes above could be private, and
`RegexMatch` could share the name tables of its program. This is a language question for a later
review; nothing was implemented for it.
