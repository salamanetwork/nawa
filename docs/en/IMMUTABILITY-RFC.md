# Immutability and ownership (study)

[English](IMMUTABILITY-RFC.md) | [العربية](../ar/IMMUTABILITY-RFC.md)

**Status: option A is implemented as library types: [Read-only views](READ-ONLY.md). The rest is not. The text
below is the study as it was written before.**

## What exists

- `let`, `immut` and `const` fix the **binding**. `immut a = [1, 2]; a.add(3);` is allowed, and so is changing
  `a` through `var b = a;`. An `immut` parameter does not protect the caller's array.
- An object's fields are written only by its class, so a class with no changing method is already immutable,
  as far as its arrays and maps are not handed out.
- [Ownership](OWNERSHIP.md) has exclusive owners (`OwnedBuffer`), `move`, and `borrow` / `borrow mut` views,
  checked at compile time. These apply to buffers only, not to managed arrays or objects.

## The need

A library that returns its internal array must either copy it on every call or trust the caller. Regex copies.

## Options

| Option | What it gives | Cost and limits |
| --- | --- | --- |
| A. A read-only **type** for arrays, maps and sets (a view without the changing methods) | a getter returns it in constant time; the compiler refuses writes | a new type and conversions; shallow: elements stay what they are |
| B. `immut` makes the object frozen | nothing to declare | breaks existing programs; needs a rule for aliases. **Rejected** |
| C. Deep immutable values (checked at creation) | safe to share between tasks | every class must say whether it is immutable; larger design |
| D. Extend borrowing to managed objects | exclusive or shared access, checked | aliases of managed objects are unknown today; very large |

## Recommendation

- **A** first. An `Array of T` may be given where a read-only one is expected, never the reverse. It is a view
  and not a copy: the owner can still change the content, and the documentation must say so.
- Keep it **shallow** and name it so. Deep immutability (C) is designed together with concurrency
  ([NUCA](NUCA-ROADMAP.md)), where it earns its cost.
- Do not change what `immut` means.
- Ownership transfer stays `move` on owned buffers.

## Questions for the owner

1. The name of the read-only types.
2. May a read-only view be converted back with `copy()` only? (recommended)
