# Equality

[English](EQUALITY.md) | [العربية](../ar/EQUALITY.md)

`==` and `!=` ask what is **in** a value for values, and **which one** it is for objects.

| value | `==` is true when |
| --- | --- |
| numbers, `Bool`, `Char`, `String` | the values are equal |
| `Float` | as IEEE 754 says: `NaN` equals nothing, `-0.0 == 0.0` |
| array, `List`, tuple | the same length and equal items in order |
| rectangular array | the same sizes and equal items |
| `Map` | the same keys, each with an equal value, in any order |
| `Set` | the same items, in any order |
| record, enum case with data | the same kind and equal fields |
| class object | it is the same object |
| function value | not comparable |

The rules apply at every depth, and also to what `Any` holds. Values that hold themselves are
compared to the end: two such values are equal when no difference can be reached. Deep nesting uses
no stack. A container that holds a `NaN` is not equal to itself.

Through `Any`, an array and a `List` are different kinds of container and are not equal.

## The very same object

`Memory.same(a, b)` asks whether two names hold one array, map, record or object. Numbers, `Bool`,
`Char` and texts have no identity; for them it compares values.

```nawa
import Nawa.IO;

function main() as Void
    var a = [1, 2];
    var b = [1, 2];
    echo! a == b;
    echo! Memory.same(a, b);
end
```

```text
true
false
```

## What changed

This is a deliberate change of behaviour.

- A record that holds an array, map or set used to compare **which object** it held. It now compares
  what is in it. The same holds for `contains` on arrays of such values, and for `assert a == b`.
- `==` between two `Set`s used to ask whether they were one set. It now compares the items.
- `==` between two arrays, maps, lists or tuples used to be refused. It is now allowed.
- A record with a `Float` field holding `NaN` used to equal itself. It no longer does.

A program that relied on the old answer writes `Memory.same`.

## Equality is not hashing

Being comparable does not make a value a key: `Map` keys and `Set` items are `Int`, `Float`,
`String`, `Char`, `Bool` and plain enum values. Arrays, maps, records and objects are not keys. A
class cannot define its own `==`.

## `Float` keys

`-0.0` and `0.0` are one key, kept as `0.0`. The infinities are ordinary keys. A `NaN` is never a
key: adding, reading, asking for or removing one stops the program with `NaN cannot be a Map key`.
