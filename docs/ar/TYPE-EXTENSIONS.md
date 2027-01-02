# ‏RFC: توسيع الأنواع

[English](../en/TYPE-EXTENSIONS.md) | [العربية](TYPE-EXTENSIONS.md)

الحالة: مُنفَّذ في الـ front end المكتوب بلغة NAWA (المرحلة M6 والبند 5 من تكليف يناير 2027). والـ front
end القديم لا يقرأ الأشكال الجديدة في هذه الصفحة.

تضيف `extend` إلى نوع موجود. وفي الـ method تكون `self` هي القيمة.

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

## ما الذي يمكن توسيعه

| النوع | Methods | `static function` |
|---|---|---|
| class أو record أو struct | نعم | نعم |
| class عام: `extend Box of T` (كل `Box`) أو `extend Box of Int` (هذا وحده) | نعم | `extend Box` أو `extend Box of T` |
| enum | لا | نعم |
| `Int` و`Bool` و`String` و`Char` و`Float` و`Decimal` و`List` و`Array of T` و`Map of (K, V)` | نعم | لا |
| interface أو عدد محدد الحجم | لا | لا |

## قواعد الـ methods

1. تُختار الـ method وقت الترجمة من النوع المصرَّح به للقيمة. وهي ليست virtual: لا تأخذ مكانًا في جدول
   الـ class.
2. العضو الأصلي له الأولوية دائمًا. وإضافة method باسم يملكه الـ class أو أحد آبائه خطأ ترجمة. ويجوز
   لـ class ابن أن يصرّح بالاسم نفسه لاحقًا؛ وعندئذٍ تُستعمل method الابن لقيمة من نوعه.
3. الـ method المضاف إلى class متاح لأبنائه أيضًا.
4. التوسيع كود من الخارج: يقرأ ويستدعي الأعضاء العامة فقط (لا الـ private ولا الـ protected)، ولا يغيّر حقل
   `var`، ولا يكون `mutating` على class.
5. تخطيط الـ object لا يتغير، ولا يمكن إضافة حقل.
6. إضافة اسم واحد مرتين إلى نوع واحد خطأ ترجمة. ويسري ذلك بين `extend Box of T` و`extend Box of Int`
   على `Box of Int`.
7. في `extend Box of T` تختار أنت الأسماء بعد `of`، بالترتيب الذي يصرّح به `Box`. وإذا كانت الأسماء كلها
   أنواعًا صار التوسيع لتلك النسخة وحدها. وتسري قيود `Box`.

## الدوال الـ static

تُستدعى `static function` على النوع: `Point.origin()`، و`Point.origin` قيمة دالة. وهي كود من الخارج
أيضًا. والاسم الذي يملكه النوع (عضو أو static أو case) خطأ، وكذلك إضافته مرتين. وفي الـ class العام
تُستنتج الأنواع التي تظهرها في الـ parameters أو النتيجة كما في أي دالة عامة: `extend Box` ثم
`static function of_ of T(item as T) as Box of T`.

## الـ methods كقيم

`value.method` دالة تستدعي الـ method المضاف على تلك القيمة، كما في method الـ class: `40.plus` و
`numbers.second` و`"nawa".contains`. ولا تكون الـ method الـ `mutating` ولا العامة ولا method الـ struct
قيمةً؛ فاكتب قيمة دالة.

## أين يظهر التوسيع

كل ما تضيفه `extend` (الـ methods والدوال الـ static وما تعطيه كقيم) يُستعمل في الملف الذي يصرّح به وفي
الملفات التي تستورد ذلك الملف **مباشرةً**. واستيراد ملف لا ينقل معه ما يستورده، و`public import` يمرّر
الأسماء فقط ولا يمرّر `extend` أبدًا. ولا يغيّر شيئًا كون ملفات أخرى يحمّلها البرنامج. وmethods المكتبة
القياسية تظهر في كل مكان.

## المكتبة القياسية لا تُستبدل أبدًا

لا يجوز لـ `extend` في البرنامج أن تضيف method باسم تملكه المكتبة القياسية لذلك النوع (`contains` على
`String`، و`add` أو `shuffle` على مصفوفة، وهكذا).

**تغيير في السلوك.** قبل هذه القاعدة كانت مثل هذه الـ method تُستعمل بدل method المكتبة في كود البرنامج
نفسه. والبرنامج الذي فعل ذلك يحصل الآن على خطأ يسمّي الـ method. أعطِ method الخاص بك اسمًا آخر
(`containsIgnoringCase`) وغيّر استدعاءاته؛ وعندئذٍ تعني `self.contains(...)` بداخله method المكتبة كما تُقرأ.

## توسيع module قياسي

تضيف `extend module` ثوابت ودوال إلى ما يقدمه module قياسي. والملف يستورد الـ module. وتُكتب الأعضاء
الجديدة كأعضاء الـ module نفسه، في الملف الذي يصرّح بها وفي الملفات التي تستورده. والاسم الموجود أصلًا خطأ:
لا يُستبدل شيء، ولا يُنسخ شيء من المكتبة.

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

والثابت يأخذ قيمة حرفية كأي ثابت.

## غير مدعوم

- method عامة في `extend Box of T` تصنع `Box of U` بـ `U` خاصة بها.
- `static` على الأنواع المدمجة وعلى `Array of T` و`Map`؛ والثوابت والحقول الـ static.
- `extend` لـ interface أو لعدد محدد الحجم.
- `Box of Int.make()` لدالة static مضافة إلى `Box`: اكتب `Box.make(...)` ودع الـ arguments تحدد الأنواع.
