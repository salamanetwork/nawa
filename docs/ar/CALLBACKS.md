# الـ callbacks (قيم الدوال)

[English](../en/CALLBACKS.md) | [العربية](CALLBACKS.md)

ما تستطيعه قيم الدوال اليوم، وما لا تستطيعه، وكلفتها. الاختبارات في `tests/newfront/lambdas.nw` و `methodrefs.nw` (للـ front end المكتوب بـ Nawa فقط) و `tests/callbacks.rs`، وكل برنامج
فيها يعطي الكلمات نفسها في الواجهة المكتوبة بـ Nawa، وفي الواجهة المكتوبة بـ Rust، وعلى الـ VM،
ومبنياً بالـ native مع `NAWA_GC_STRESS=1`.

## جدول القدرات

اتفقت أعمدة الفحص الأربعة (واجهة Nawa، والواجهة القديمة، والـ VM، والـ native) في كل صف، فذُكرت حالة
واحدة.

| القدرة | الحالة |
| --- | --- |
| الدوال المسماة قيماً و arguments، وأنواع الدوال | منفذة ومختبرة |
| الـ lambdas: أنواع مكتوبة أو مستنتجة، وصيغة `=>` أو الكتلة | منفذة ومختبرة |
| دوال ترجع دوالاً، والتداخل، والـ recursion عبر مجموعة | منفذة ومختبرة |
| في المتغيرات والحقول والمصفوفات والـ maps والـ channels | منفذة ومختبرة |
| قيم دوال تقبل `null` | منفذة: `function?(Int) as Int` |
| التقاط نسخة، أو مشاركة المتغير حين تغيره قيمة دالة | منفذة ومختبرة (أُصلح عيب) |
| دوال وclasses عامة تأخذ callbacks: مقارنات ومختارات ومختزلات وزوار | منفذة ومختبرة |
| lambda بلا أنواع قبل الـ argument الذي يحدد `T` | منفذة ومختبرة (أُصلح عيب) |
| أسماء محلية تطابق اسم دالة عامة | منفذة ومختبرة (أُصلح عيب) |
| استنتاج `T` لدالة تُنسخ لكل نوع | غير موجود: اكتب `name of T(...)` |
| method عامة لها `of U` تبني `Box of U` | منفّذ ومتحقق منه |
| دالة عامة قيمةً | منفّذ في الـ front end المكتوب بـ Nawa: ‏`name of Int`، أو من نوع الدالة المنتظر. وما له constraint مثل `T as Number` يُنادى فقط |
| مراجع الـ methods ‏(`object.method` و `Class.method`) | منفذة في الـ front end المكتوب بـ Nawa: انظر أدناه |
| كتلة lambda بلا `as`: نوع الإرجاع من المكان المستقبِل أو من أول `return` | منفذة في الـ front end المكتوب بـ Nawa |
| دالة لها `throws` قيمةً، و lambda ترمي خطأ | منفذة في الـ front end المكتوب بـ Nawa: ‏`function throws(A) as R` |
| `requires` و `ensures` على lambda | غير موجود: العقود تبقى على الدوال المسماة |
| مخازن مملوكة أو قيم مستعارة داخل lambda | ترفضها قواعد الملكية |
| parameters من نوع `ref` تستعملها قيمة دالة | ترفضها قواعد الـ parameters |
| تمرير دالة Nawa إلى C | في البرامج المبنية، أثناء الاستدعاء فقط: [FFI المرحلة 3](FFI-CALLBACKS-RFC.md) |

## مراجع الـ methods وأنواع الإرجاع غير المكتوبة

هاتان الميزتان في الـ front end المكتوب بـ Nawa. والـ front end القديم يرفضهما.

```nawa
import Nawa.IO;

class Counter
    public
        property step as Int = 10;

        function add(a as Int) as Int
            return a + self.step;
        end

        static function twice(a as Int) as Int
            return a * 2;
        end
    end
end

function apply(f as function(Int) as Int) as Int
    return f(1);
end

function main()
    var c = new Counter();
    echo! apply(c.add);
    echo! apply(Counter.twice);
    echo! apply(function(a)
        return a * 7;
    end);
end
```

- `object.method` يقرأ الكائن مرة واحدة، وقت إنشاء القيمة، ويحتفظ بالكائن نفسه (لا بنسخة).
  وكل استدعاء هو استدعاء method عادي: تسري عليه الـ overriding و `requires` و `ensures` والـ invariants.
- لا يمكن الإشارة إلى method خاصة إلا من المكان الذي يمكن استدعاؤها منه.
- المرفوض: الـ method العامة، والـ method التي لها `throws`، والـ method التي لها parameter من نوع
  `ref` أو `params`، وmethod الـ struct (لأن القيمة ستحمل نسخة). والـ methods التي أضافها `extend`
  وmethods الأنواع المدمجة ليست مراجع methods.
- كتلة الـ lambda بلا `as` ترجع ما يقوله المكان المستقبِل. وحين لا يقول شيئاً (أو يذكر نوعاً عاماً)
  يحدد أول `return` النوع، والكتلة التي ليس فيها `return` لا ترجع شيئاً. ومع `=> value` حيث يُنتظر
  `T?` يُقبل `T`.

## الدوال التي قد ترمي خطأ

‏`function throws(Int) as Int` نوع دالة قد ينتهي استدعاؤها بـ `Error`. (كلمة `throws` داخل النوع، فلا
تُقرأ `as function throws(Int) as Int` أبداً على أنها عبارة `throws` للدالة الجاري تعريفها.) في الـ
front end المكتوب بـ Nawa.

```nawa
import Nawa.IO;

function half(a as Int) as Int throws Error
    if a % 2 != 0 then
        throw new Error("odd ${a}");
    end
    return a / 2;
end

function apply(f as function throws(Int) as Int, a as Int) as Int throws Error
    return f(a);
end

function main()
    try
        echo! apply(half, 8);
        echo! apply(half, 3);
    catch e as Error
        echo! e.message;
    end
end
```

- استدعاء قيمة كهذه كاستدعاء دالة `throws Error`: استعمل `try` أو أعلن `throws`. والنوع لا يسمي class
  خطأ بعينه، فـ `catch e as Error` هي التي تغطيه، ويمكن أن تسبقها `catch` أضيق.
- الدالة التي لا تفشل تصلح حيث تُطلب دالة قد ترمي، لا العكس. والمصفوفات والـ maps وغيرها من
  الحاويات للنوعين أنواع مختلفة.
- الدالة أو الـ method المسماة التي `throws` لها هذا النوع حين تُستعمل قيمة. والـ lambda ترمي فقط
  حيث يُنتظر هذا النوع: `var f as function throws(Int) as Int = function(x) => half(x);`.
- المرفوض: `spawn` لقيمة كهذه، وتمريرها إلى method مكتبة تأخذ دالة عادية (`map` و `filter` ...)،
  وتمريرها إلى C.
- تحتفظ الأخطاء بالـ class والرسالة والـ stack. وعقود الدالة المستدعاة تُفحص عند كل استدعاء.

## قواعد يجب معرفتها

- لا تغير الـ lambda ‏`self`، ولا اسم `for` أو `catch` أو `case`، ولا parameter للـ lambda المحيطة بها.
- المتغير المشترك الذي نوعه يقبل `null` لا يضيّقه `!= null`، لأن استدعاءً بينهما قد يغيره. انسخه
  إلى متغير آخر أولاً.
- تتناوب الـ tasks واحدة بعد الأخرى، فالمتغير المشترك الذي تغيره مهمتان لا يحدث فيه data race،
  وترتيب التغييرات يتبع ترتيب تشغيل الـ tasks.
- الاستدعاء عبر قيمة دالة استدعاء واحد. والحد الذي تحسبه خوارزمية (مثل عدد العقد التي يفتحها بحث)
  لا يحد العمل الجاري داخل الـ callbacks.

## الكلفة

أفضل 7 مرات تشغيل على جهاز Linux x86-64 واحد: الزمن وذروة الذاكرة. هي قياسات لجهاز واحد وليست
وعوداً.

| البرنامج | VM | native |
| --- | --- | --- |
| 5,000,000 استدعاء مباشر | 0.86 s, 20 MB | 0.006 s, 15 MB |
| نفسها عبر قيمة دالة مسماة | 0.99 s, 20 MB | 0.039 s, 15 MB |
| عبر lambda لا تلتقط شيئاً | 1.03 s, 20 MB | 0.028 s, 15 MB |
| عبر lambda تلتقط قيمة واحدة | 1.23 s, 20 MB | 0.059 s, 15 MB |
| دالة عامة، وقيمة دالة واحدة يعاد استعمالها | 0.86 s, 20 MB | 0.029 s, 15 MB |
| دالة عامة، وقيمة دالة جديدة لكل استدعاء | 1.53 s, 20 MB | 0.69 s, 21 MB |
| merge sort مستقر لـ 100,000 عدد مع callback | 1.00 s, 22 MB | 0.14 s, 19 MB |
| إنشاء وإسقاط 2,000,000 قيمة دالة تلتقط متغيراً | 0.69 s, 20 MB | 0.36 s, 21 MB |

حلقة الاستدعاء المباشر في الـ native قصيرة بحيث يحذف clang معظمها. والـ lambda المكتوبة داخل حلقة
تصنع قيمة جديدة في كل دورة حتى لو لم تلتقط شيئاً، فاكتبها قبل الحلقة حين تكون الحلقة حرجة. والذاكرة
تُستعاد: مع `NAWA_MAX_MEMORY` قدرها 16,000,000 بايت تنتهي البرامج التي تحجز، أما إبقاء 10,000,000
قيمة دالة حية تحت حد 32,000,000 بايت فيتوقف برسالة `memory limit exceeded` على الـ VM وفي الـ native.

## للمكتبة القياسية

- يمكن الاعتماد على: المقارنات العامة، والشروط، ومختارات المفاتيح، والتحويلات، والمختزلات، والزوار،
  ومعالجات الأحداث، مخزنة في classes عامة، وعلى أنواع المستخدم.
- اكتب type arguments للخوارزميات العامة التي تستدعي نفسها أو غيرها.
- لا تأخذ `function(T) as R` إلا لـ callbacks لا تفشل بـ `throw`، وإن كانت تفشل فلترجع `Result of R`.
- عينة مختبرة من هذه الخوارزميات في `tests/callbacks/workload.nw`.

نقاط التصميم المفتوحة في [المقترح](CALLBACK-CONTRACTS-RFC.md).

## الدالة العامة قيمةً

حيث يُنتظر نوع دالة، يعني اسم الدالة العامة قيمةَ دالة تناديها: ‏`same` تقوم مقام `function(a) => same(a)` بأنواع
parameters النوع المنتظر. وهذا في الـ front end المكتوب بـ Nawa.

```nawa
import Nawa.IO;

function same of T(value as T) as T
    return value;
end

function apply(f as function(Int) as Int) as Int
    return f(2);
end

function main() as Void
    var f as function(String) as String = same;
    echo! f("a");
    echo! apply(same);
end
```

```text
a
2
```

- يجب أن يحدد النوع المنتظر كل type parameter. وتبقى `var f = same;` محتاجة إلى `same of Int`.
- الدالة العامة التي لها constraint تُنسخ لكل نوع ولا تكون قيمة. اكتب قيمة دالة حول النداء.
- الـ method العامة ليست method reference؛ اكتب قيمة دالة.

