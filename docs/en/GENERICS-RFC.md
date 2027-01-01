# RFC: one generic type system (NUGTS)

[English](GENERICS-RFC.md) | [العربية](../ar/GENERICS-RFC.md)

Status: approved by the assignment of January 2027 (milestone M4). The table at the end says what
is implemented; a row that is not marked done does not work yet.

## 1. What generics are

A generic declaration is a template. Each use with types, such as `Box of Int`, makes a real class
or function in which `T` is replaced by `Int` (monomorphization). The copy is then checked and
compiled like any other declaration. There is no `Any` inside, no boxing added to make generics
work, and no new form in the module file.

- **Identity** is the declaration plus the type arguments: `Box of Int` and `Box of String` are two
  types, and neither converts to the other.
- **Cost:** one copy per distinct list of types. At most 200 copies are made, which stops a type that
  keeps creating larger types.

## 2. Static members

`Box of Int.make()` calls a static function of that instantiation. A static variable belongs to the
instantiation, not to the declaration: `Box of Int` and `Box of String` each have their own. A value
shared by every instantiation belongs in an ordinary class or module.

## 3. Interfaces and inheritance

```
interface Shower of T
    function show(value as T) as String;
end

class Text implements Shower of Int ... end
class Named of T inherits Base of T ... end
```

A generic interface or parent is instantiated like a class. A class cannot take a type parameter
itself as its parent (`inherits T`).

## 4. Aliases

`type Same of T = Pair of (T, T);` names a type with its parameters. An alias adds no new type:
`Same of Int` is `Pair of (Int, Int)`.

## 5. Calls and inference

- `object.method of Int(x)` gives the types of a generic method in writing (not done yet).
- Where a place has a written type, a constructor may leave its types out:
  `var box as Box of Int = new Box(5);`, and the same for `return` and a property with a type.
- Types of a generic function or method are taken from its arguments, as before.
- Taking the types of a constructor from its arguments alone (`new Box(5)` with nothing else) is
  **not** part of this milestone: generics are expanded before types are checked, so it needs a
  design of its own.

## 6. Privacy across instantiations

Code of `Box of String` may read a private member of a `Box of Int`: both are the code of `Box`,
which the author of `Box` wrote. Writing a private member of another object stays refused, as
everywhere.

## 7. Constraints

There is one mechanism, `of T as Name`, checked at compile time for each instantiation. `Name` is an
interface, a class, or one of:

| name | the types it allows |
| --- | --- |
| `Number` | `Int`, `Float`, the sized integers, `Decimal` |
| `Comparable` | numbers, `String`, `Char`: `<` works |
| `Equatable` | types for which `==` is defined |
| `Hashable` | types that may be a `Map` key or a `Set` element |

Several constraints on one parameter, and `Iterable`, are left for a later step.

## 8. Text from a generic value

`"${value}"` works for every `T` that can be shown, without going through `Any`. It is the supported
way; `String(value)` stays a conversion of the built-in types.

## 9. Record, struct and native record

| | `record` | `struct` | `native record` |
| --- | --- | --- | --- |
| purpose | a value: equality and printing by content | a record whose fields may be set through the variable that holds it | memory laid out as C lays it out |
| generic | yes | yes | no: a C layout must be one fixed layout |

Making generics does not change the C layout rules: only `native record` has one.

## 10. Not in this milestone

A generic interface that inherits a generic interface, generic extensions and generic operators (milestones M6 and M7), variance, higher-kinded types and
specialization by hand.

## 11. State

Implemented in the front end written in Nawa; the legacy front end refuses the new syntax.

| part | state |
| --- | --- |
| static members (`Box of Int.make()`, `Box of Int.made`) | done |
| generic interfaces, `implements`, `inherits Base of T` | done |
| generic type aliases | done |
| constructor types from the written type of a place | done |
| private read across instantiations | done |
| `Equatable`, `Hashable` | done |
| explicit types for a generic method | not done |
| constructor types from arguments only | not designed |
| several constraints on one parameter, `Iterable`, `Stringifiable` | not done |
