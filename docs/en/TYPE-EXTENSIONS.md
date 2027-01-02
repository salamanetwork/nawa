# RFC: type extensions

[English](TYPE-EXTENSIONS.md) | [العربية](../ar/TYPE-EXTENSIONS.md)

Status: first part approved by the January 2027 assignment (milestone M6) and implemented in the
front end written in NAWA.

## Syntax

`extend` adds methods to a type that is already there. `self` is the value.

```nawa
import Nawa.IO;

record Point(x as Int, y as Int)
end

extend Point
    function sum() as Int
        return self.x + self.y;
    end
end

extend Int
    function isEven() as Bool
        return self % 2 == 0;
    end
end

function main(args as Array of String) as Void
    var p = new Point(1, 2);
    echo! p.sum();
    echo! p.sum().isEven();
end
```

## What may be extended

| Type | State |
|---|---|
| `String`, `Char`, `Float`, `Decimal`, `List`, `Array of T`, `Map of (K, V)` | Available before |
| `Int`, `Bool` | New |
| A class, record or struct that takes no `of` | New |
| A generic class such as `Box of T`, an interface, an enum, a sized number | Not yet |

## Rules for classes, records and structs

1. The method is chosen when the program is compiled, from the declared type of the value. It is not
   virtual: it never takes a place in the class's table.
2. A member always comes first. Adding a method whose name the class or one of its parents already
   has is a compile error. A child class may declare the same name later; for a value of the child
   type the child's method is used.
3. A method added to a class is there for its child classes too.
4. The extension is outside code: it reads and calls only public members, it cannot change a `var`
   field, and it cannot be `mutating`. A `property` can be set, as any other code can.
5. The layout of the object does not change, and no field can be added.
6. Adding one name twice to one type is a compile error.

## Not decided yet

Static methods and constants added to a type or a module (`extend module`), explicit activation of an
extension by the importing file, and extensions of generic classes need their own design. Today an
extension of a loaded file is seen by the whole program. A program's method on a built-in type may
still have the name of a library method, and it is used for the program's own code, as before.

## Where an extension is seen

An added method can be called in the file that declares it and in the files that import that file
directly. Importing a file does not pass on what it imports, and `public import` passes on names only, never
`extend`. The methods of the standard library
are seen everywhere. Two extensions that add one name to one type are still an error.

## Extending a standard module

`extend module` adds constants and functions to what a standard module offers. The file imports
the module. The new members are written as the module's own, in the file that declares them and
in the files that import it. A name that is already there is an error: nothing is replaced, and
nothing of the library is copied.

```nawa
import Nawa.IO;
import Nawa.Math;

extend module Nawa.Math
    const E as Float = 2.5;
    function square(x as Float) as Float
        return x * x;
    end
end

function main() as Void
    echo! Math.E;
    echo! Math.square(3.0);
end
```

```text
2.5
9.0
```

A constant takes a literal value, as every constant does.
