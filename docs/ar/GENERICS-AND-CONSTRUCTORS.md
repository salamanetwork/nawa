# الأنواع العامة والـ constructors

[English](../en/GENERICS-AND-CONSTRUCTORS.md) | [العربية](GENERICS-AND-CONSTRUCTORS.md)

هذه تحتاج إلى الـ front end المكتوب بلغة Nawa (وهو الافتراضي)؛ أما `--legacy-front` فلا يقرأها.
القواعد في [الدليل](GUIDE.md).

## الـ methods العامة (generic)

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

## أكثر من constructor و accessors بعد `with` وعدة قيود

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
