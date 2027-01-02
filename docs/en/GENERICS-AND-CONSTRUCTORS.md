# Generics and constructors

[English](GENERICS-AND-CONSTRUCTORS.md) | [العربية](../ar/GENERICS-AND-CONSTRUCTORS.md)

These need the front end written in Nawa (the default one); `--legacy-front` does not read them.
The rules are in the [guide](GUIDE.md).

## Generic methods

```nawa
import Nawa.IO;

class Maker
    public
        function wrap of T(value as T) as Array of T
            return [value, value];
        end
    end
end

function main() as Void
    var maker = new Maker();
    echo! maker.wrap(1);
    echo! maker.wrap of String("a");
end
```

```text
[1, 1]
[a, a]
```

## Generic classes: several constructors, and types read off the values

`new Box(5)` makes a `Box of Int`: every constructor that takes the values is asked what `T` is,
and they must agree. Then the constructor is chosen as for any class. The type must be written
(`new Box of Int(5)`, or a declared type on the left) when:

- the values do not say it, as in `new Box()` or `new Box(null)`;
- two constructors give different answers, as `Box(value as T)` and `Box(all as Array of T)` do
  for an array;
- the value's type is the `T` of the generic function being written.

A parameter that names a generic class, such as `next as Node? of T`, says nothing about `T`; it is
checked once `T` is known. Note that `Node of T?` means a `Node` of `T?`.

```nawa
import Nawa.IO;

class Box of T
    public
        property item as T with private set;
        property count as Int with private set;

        function Box(item as T, count as Int = 1)
            self.item = item;
            self.count = count;
        end

        function Box(first as T, second as T, third as T)
            self(third, 3);
        end

        function show() as String
            return "${self.item} x${self.count}";
        end
    end
end

function main() as Void
    echo! new Box(5).show();
    echo! new Box("a", "b", "c").show();
    var price as Box of Float = new Box(1.5);
    echo! price.show();
end
```

```text
5 x1
c x3
1.5 x1
```

## Several constructors, `with` accessors and several constraints

```nawa
import Nawa.IO;

class Money
    public
        property amount as Int with private set;
        property unit as String with public get and private set;

        function Money(amount as Int, unit as String = "EGP")
            self.amount = amount;
            self.unit = unit;
        end

        function Money(text as String)
            self(text.length);
            self.amount *= 2;
        end

        function show() as String
            return "${self.amount} ${self.unit}";
        end
    end
end

function biggest of T as Number and Comparable(a as T, b as T) as T
    if a > b then
        return a;
    end
    return b;
end

function main() as Void
    echo! new Money(5).show();
    echo! new Money("abc").show();
    echo! biggest(3, 9);
end
```

```text
5 EGP
6 EGP
9
```
