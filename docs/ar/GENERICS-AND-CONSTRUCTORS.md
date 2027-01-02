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

## الـ classes العامة: عدة constructors، واستنتاج النوع من القيم

تُنشئ `new Box(5)` كائنًا من النوع `Box of Int`: يُسأل كل constructor يقبل القيم عن ماهية `T`، ويجب
أن تتفق الإجابات. ثم يُختار الـ constructor كما في أي class. وتجب كتابة النوع (`new Box of Int(5)`،
أو نوع معلن على اليسار) في الحالات الآتية:

- القيم لا تدل عليه، كما في `new Box()` أو `new Box(null)`؛
- اثنان من الـ constructors يعطيان إجابتين مختلفتين، مثل `Box(value as T)` و `Box(all as Array of T)`
  مع مصفوفة؛
- نوع القيمة هو `T` الخاص بالدالة العامة التي تكتبها.

والمعامل الذي يسمي class عامًا، مثل `next as Node? of T`، لا يدل على `T`، ويُفحص بعد معرفتها. ولاحظ أن
`Node of T?` معناها `Node` من `T?`.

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
