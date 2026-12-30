# سلوك Nawa

[English](../en/SEMANTICS.md) | [العربية](SEMANTICS.md)

الحالة: **مرجع ملزم.** الـ VM و`nawa build` لازم يطلّعوا نفس النتيجة في كل بند هنا.
كل مثال بيتشغّل مع `cargo test`.

## 1. ترتيب التنفيذ

التعبيرات بتتحسب من الشمال لليمين. في `a[i] = v` بيتحسب `a` و`i` وبعدين `v`.
المعاملات المسمّاة كمان بتتحسب **بترتيب كتابتها**، وبعدها القيم الافتراضية بترتيب تعريفها.

```nawa
import Nawa.IO;

function say(n as Int) as Int
    echo! n;
    return n;
end

function two(a as Int, b as Int) as Void
end

function main(args as Array of String) as Void
    two(say(1), say(2));
    two(b = say(4), a = say(3));
    var list = [0];
    list[say(0)] = say(5);
end
```

```text
1
2
4
3
0
5
```

## 2. الأعداد الصحيحة

الـ overflow خطأ، مش لف. القسمة على صفر خطأ.

```nawa
function main(args as Array of String) as Void
    var big = 9223372036854775807;
    big += 1;
end
```

```error
integer overflow
```

```nawa
function main(args as Array of String) as Void
    var zero = 0;
    var x = 1 / zero;
end
```

```error
division by zero
```

## 3. Float و Decimal

`Float` بيتبع IEEE 754، فالقسمة على صفر مش خطأ. في `Decimal` خطأ.

## 4. طباعة Float

دايمًا فيها `.0` لو عدد صحيح، والأعداد الكبيرة جدًا والصغيرة جدًا بصيغة `e`.

```nawa
import Nawa.IO;

function main(args as Array of String) as Void
    var zero = 0.0;
    echo! 2.0;
    echo! 0.1 + 0.2;
    echo! 1.0 / zero;
    echo! -1.0 / zero;
    echo! zero / zero;
    echo! 100000000000000000000.0 * 10.0;
    echo! 0.0000001;
end
```

```text
2.0
0.30000000000000004
inf
-inf
NaN
1e21
1e-7
```

## 5. ترتيب Map و Set

بترتيب الإضافة. تعديل قيمة مفتاح موجود بيسيبه مكانه، وحذفه وإضافته تاني بينقله للآخر.

```nawa
import Nawa.IO;

function main(args as Array of String) as Void
    var m = ["a": 1, "b": 2, "c": 3];
    m.remove("a");
    m["a"] = 9;
    m["b"] = 5;
    echo! m.keys().join(",");

    var s = new Set of String();
    s.add("x");
    s.add("y");
    s.remove("x");
    s.add("x");
    echo! s.items().join(",");
end
```

```text
b,c,a
y,x
```

## 6. العقود

`requires` قبل الدالة، و`ensures` بعد ما ترجع عادي (مش لو رمت خطأ).
`invariant` بيتفحص بعد إنشاء الـ object، وبعد كل استدعاء من براه حتى لو خرج بخطأ. الاستدعاء من جوه الـ object ما بيتفحصش.

```nawa
import Nawa.IO;

class Counter
    invariant self.n >= 0

    private
        var n as Int = 0;
    end

    public
        function dip() as Void
            self.n = -1;
            self.n = 0;
        end

        function inside() as Void
            self.breakIt();
            self.n = 0;
        end

        function breakIt() as Void
            self.n = -1;
        end
    end
end

function main(args as Array of String) as Void
    var c = new Counter();
    c.dip();
    c.inside();
    echo! "fine";
    c.breakIt();
end
```

```error
invariant
```

## 7. النصوص

العد والفهرسة بالحروف (Unicode scalar values)، مش البايتات. `length` و`s[i]` سرعتهم ثابتة
مهما كان النص طويل (أول وصول لنص فيه حروف غير ASCII بيبني فهرس مرة واحدة).
النص ما بيتغيرش.

```nawa
import Nawa.IO;

function main(args as Array of String) as Void
    var s = "a😀ن";
    echo! s.length;
    echo! s[2];
    echo! s[1..2];
end
```

```text
3
ن
😀ن
```

## 8. أخطاء التشغيل

الـ overflow والخروج عن الحدود والمدى والعقود المكسورة **بتوقف البرنامج**، و`catch` ما بتمسكهاش.
`catch` بتمسك اللي اترمى بـ `throw` بس.

```nawa
import Nawa.IO;

function main(args as Array of String) as Void
    var a = [1];
    try
        var x = a[5];
    catch e as Error
        echo! "caught";
    end
end
```

```error
out of range
```
