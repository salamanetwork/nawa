# RFC: type extensions

[English](TYPE-EXTENSIONS.md) | [العربية](../ar/TYPE-EXTENSIONS.md)

Status: implemented in the front end written in NAWA (milestone M6 and item 5 of the January 2027
assignment). The old front end does not read the forms of this page that are new.

`extend` adds to a type that is already there. In a method, `self` is the value.

```nawa
import Nawa.IO;

record Point(x as Int, y as Int)
end

class Box of T
    public
        property item as T;

        function Box(item as T)
            self.item = item;
        end
    end
end

extend Point
    static function origin() as Point
        return new Point(0, 0);
    end

    function sum() as Int
        return self.x + self.y;
    end
end

extend Int
    function plus(n as Int) as Int
        return self + n;
    end
end

extend Box of T
    function pair() as Array of T
        return [self.item, self.item];
    end
end

extend Box of Int
    function next() as Int
        return self.item + 1;
    end
end

function main() as Void
    echo! Point.origin();
    var sum = new Point(2, 3).sum;
    echo! sum();
    var add = 40.plus;
    echo! add(2);
    echo! new Box("a").pair();
    echo! new Box(7).next();
end
```

```text
Point(x: 0, y: 0)
5
42
[a, a]
8
```

## What may be extended

| Type | Methods | `static function` |
|---|---|---|
| A class, record or struct | yes | yes |
| A generic class: `extend Box of T` (every `Box`) or `extend Box of Int` (that one) | yes | `extend Box` or `extend Box of T` |
| An enum | no | yes |
| `Int`, `Bool`, `String`, `Char`, `Float`, `Decimal`, `List`, `Array of T`, `Map of (K, V)` | yes | no |
| An interface, a sized number | no | no |

## Rules for methods

1. The method is chosen when the program is compiled, from the declared type of the value. It is not
   virtual: it never takes a place in the class's table.
2. A member always comes first. Adding a method whose name the class or one of its parents already
   has is a compile error. A child class may declare the same name later; for a value of the child
   type the child's method is used.
3. A method added to a class is there for its child classes too.
4. The extension is outside code: it reads and calls only public members (never private or
   protected ones), it cannot change a `var` field, and it cannot be `mutating` on a class.
5. The layout of the object does not change, and no field can be added.
6. Adding one name twice to one type is a compile error. That holds between `extend Box of T` and
   `extend Box of Int` for a `Box of Int`.
7. In `extend Box of T` the names after `of` are names of your choosing, in the order `Box` declares
   its own. Names that are all types make the extension one for that copy only. The constraints of
   `Box` hold.

## Static functions

`static function` is called on the type: `Point.origin()`, and `Point.origin` is a function value.
It is outside code too. A name the type already has (a member, a static, a case) is an error, and so
is adding it twice. On a generic class, the types it shows in its parameters or result are inferred
as for any generic function: `extend Box` + `static function of_ of T(item as T) as Box of T`.

## Methods as values

`value.method` is a function that calls the added method on that value, as for a method of a class:
`40.plus`, `numbers.second`, `"nawa".contains`. A `mutating` method, a generic method and a method
of a struct cannot be values; write a function value.

## Where an extension is seen

Everything `extend` adds (methods, static functions, and what they give as values) can be used in the
file that declares it and in the files that import that file **directly**. Importing a file does not
pass on what it imports, and `public import` passes names only, never `extend`. Which other files
the program happens to load changes nothing. The methods of the standard library are seen
everywhere.

## The standard library is never replaced

A program's `extend` may not add a method under a name the standard library has for that type
(`contains` on `String`, `add` or `shuffle` on an array, and so on).

**Change of behaviour.** Before this rule such a method was used instead of the library's in the
program's own code. A program that did that now gets an error that names the method. Give yours
another name (`containsIgnoringCase`) and change its calls; `self.contains(...)` inside it then
means the library's, as it reads.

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

## Not supported

- A generic method of `extend Box of T` that makes a `Box of U` of its own `U`.
- `static` on built-in types, on `Array of T` and on `Map`; static constants and fields.
- `extend` of an interface or a sized number.
- `Box of Int.make()` for a static function added to `Box`: write `Box.make(...)` and let the
  arguments give the types.
