# RFC: construction kept to a module

[English](CONSTRUCTOR-VISIBILITY-RFC.md) | [العربية](../ar/CONSTRUCTOR-VISIBILITY-RFC.md)

Status: **Approved (January 2027) and implemented** in the front end written in NAWA, as the
contextual word `module` (section "The approved form"). The sections before it record the discussion.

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

## The approved form

```nawa fragment
class Match
    public
        property text as String;

        module function Match(text as String) as Self
            self.text = text;
        end

        static function find(text as String) as Match
            return new Match(text);
        end
    end
end
```

`module` before a constructor or a static function, in a `public` part: only the file that declares it may
call it. `module` is a word only there.

- Other files cannot call it with `new`, by name, as a function value, through `super`, or by inheriting a
  class that would run it implicitly. Generic copies obey the same rule.
- It is not part of what the file offers, so its parameters may have private types.
- A class with such a constructor cannot be `Serializable`: `fromJson` would make one for anyone.
- A child in the same file may call it with `super`.
- It is a rule about source code, not a security boundary.
- Not covered: records and primary constructors, which have no place to write the word, and instance methods.
