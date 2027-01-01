# RFC: construction kept to a module

[English](CONSTRUCTOR-VISIBILITY-RFC.md) | [العربية](../ar/CONSTRUCTOR-VISIBILITY-RFC.md)

Status: **Proposed, not approved. Nothing here is implemented.**

## Motivation

A library often has a public type that only the library may create: a match result, a handle, an iterator.
Today its constructor is public, so the constructor's parameter types must be public too
([private declarations](VISIBILITY.md)), and the constructor must copy every collection it is given. The
[Regex validation](REGEX-VALIDATION.md) found 9 internal classes forced to stay public for this reason.

## What already works

- **A public interface backed by a private class, made by a public factory function.** Nothing new is needed:
  the caller cannot name the class, so it cannot construct it. This is the recommended form today. Its costs:
  the public type is an interface, so it has no fields, and every call goes through the interface.
- Class-member `private` means "inside this class". It keeps that meaning under every option below.

## Options

| Option | Form | For | Against |
| --- | --- | --- | --- |
| A | Nothing new; document the interface pattern | No language change | Interfaces only; the library's public types must be redesigned |
| B | An attribute on a constructor or static method, such as `@moduleOnly` | No keyword; also covers factory methods | Attributes do not change meaning today |
| C | A contextual word inside a `public` section, before the constructor | Reads like `private` at the top of a file | A new visibility form, and `private` would have two scopes |
| D | A class declared so that only its module constructs it | One rule for all its constructors | Cannot keep one constructor public and another not |

Recommendation: A now; B or D for a later decision. C is not recommended.

## Rules any option must settle

- **Signatures.** A module-only constructor or method is not part of what the file offers, so it may mention
  private types. Every other public signature keeps today's rule.
- **Inheritance.** A class outside the module cannot call a module-only constructor with `super`, so it cannot
  inherit from a class that has no other constructor. That has to be a clear error.
- **Other ways to construct.** Generated constructors (records), `Serializable` readers, enum cases and generic
  copies must obey the same rule, or it is not a rule.
- **Safety.** As with `private`, this is about names and construction in source, not a security boundary.

## Compatibility

No existing program uses any of these forms. NIR and the module format need no change: the check belongs to
the front end written in NAWA, and the legacy front end would have to refuse the new form.

## Testing

Refusals from another file, through `super`, through generics and through `Serializable`; construction inside
the module on the VM and built; official modules as well as local ones.

## Open questions

Is a factory method enough, without restricting constructors? Do records need it at all?
