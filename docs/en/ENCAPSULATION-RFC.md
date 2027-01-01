# Encapsulation and visibility (study)

[English](ENCAPSULATION-RFC.md) | [العربية](../ar/ENCAPSULATION-RFC.md)

**Status: option A is implemented. The current rules are in [Private declarations](VISIBILITY.md); the text below
is the study as it was written before.**

## What exists

- Class members are `public`, `private` or `protected`.
- A constructor may be `private`; `new A()` from outside is refused, so a `static` factory works.
- A field can be written only by its own class. Outside code reads public fields but cannot assign them.
- Every top-level name is visible to whoever imports the file.
- A getter that returns an array, map or object gives the caller the same one, which it may change.

## The need

A library of several types (Regex has a parser, a compiler and a machine) cannot hide its helpers: they
appear to users, can be created by them and become part of what may not change.

## Options

| Option | Solves | Cost |
| --- | --- | --- |
| A. Module-private top-level declarations (`private class ...`) | hidden helpers, types and functions | a rule for names at import; small |
| B. Package visibility (a set of files) | the same across files | needs a definition of "package", which does not exist |
| C. Nested classes | grouping | changes names, the NIR module and tools; hides nothing A does not |
| D. Do nothing; a naming convention (`Core...`) | documents intent | nothing is enforced |

## Recommendation

**A**, as the only first step:

- A private declaration is visible only in its own file.
- A public signature (parameter, result, public field, parent class, `throws`) may not name a private type.
  Without this rule a private type leaks and cannot be written by the caller.
- No nested classes. Package visibility waits for a package model.
- Controlled state needs no new feature: private field, public method, and `copy()` when an array is given out
  (see [immutability](IMMUTABILITY-RFC.md)).

Old programs keep their meaning: without the word, everything stays visible.

## Questions for the owner

1. The word: reuse `private` at top level, or another?
2. Should a library's private helpers be usable by its own tests, and how?
