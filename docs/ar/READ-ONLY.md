# عروض القراءة فقط

[English](../en/READ-ONLY.md) | [العربية](READ-ONLY.md)

`import Nawa.ReadOnly;` يوفر `ReadOnlyArray of T` و `ReadOnlyMap of (K, V)` و `ReadOnlySet of T`: مجموعة
تُقرأ ولا تُغيَّر عبر هذا المرجع.

```nawa
import Nawa.IO;
import Nawa.ReadOnly;

function main() as Void
    var numbers = [1, 2, 3];
    var view = new ReadOnlyArray of Int(numbers);
    numbers.add(4);                 // the owner still can
    echo! view.length;
    var mine = view.copy();         // a collection of its own
    mine.add(5);
    echo! "${view.length} ${mine.length}";
end
```

```text
4
4 5
```

| العرض | عمليات القراءة |
| --- | --- |
| `ReadOnlyArray of T` | `length` و `get(i)` أو `[i]` و `contains(x)` و `items()` و `copy()` |
| `ReadOnlyMap of (K, V)` | `length` و `has(k)` و `get(k)` أو `[k]` (نوعها `V?`) و `keys()` و `copy()` |
| `ReadOnlySet of T` | `length` و `contains(x)` و `items()` و `copy()` |

## `for` و `[]`

```nawa
import Nawa.IO;
import Nawa.Set;
import Nawa.ReadOnly;

function main() as Void
    var ports = new Set of Int();
    ports.add(22);
    ports.add(80);
    for port in ports do
        echo! port;
    end

    var view = new ReadOnlyArray of Int([10, 20]);
    for item in view do
        echo! item + view[0];
    end

    var stock = new ReadOnlyMap of (String, Int)(["router": 3]);
    echo! stock["router"] ?? 0;
end
```

```text
22
80
20
30
3
```

- ‏`for x in` تمر على `Set` أو `ReadOnlySet` أو `ReadOnlyArray`. ومعناها `for x in value.items()`: تسير الحلقة
  على مصفوفة جديدة فيها العناصر كما كانت عند بدايتها، فتغيير المجموعة داخل الحلقة لا يغيّر ما تمر عليه. وهذه
  المصفوفة نسخة، وكلفتها مرور واحد على العناصر.
- ‏`view[i]` في `ReadOnlyArray` و `view[key]` في `ReadOnlyMap` معناها `view.get(...)`. والكتابة فيها مرفوضة:
  `a read-only view cannot be changed`.
- هذه القواعد خاصة بـ classes المكتبة. الـ class الذي يعرّفه البرنامج بالاسم نفسه لا ينال شيئًا منها، وهي ليست
  بروتوكولًا عامًا للتكرار أو الفهرسة.

## المضمون وغير المضمون

- **لا نسخ** عند إنشاء العرض: إنه ينظر إلى المجموعة نفسها. ومن يحتفظ بتلك المجموعة يستطيع تغييرها، فيظهر
  التغيير في العرض. ليست قيمة مجمَّدة.
- **لا طريق للعودة.** العرض ليس `Array`: لا يُغيَّر، ولا يُعطى حيث يُنتظر `Array`، ولا يُفكَّك
  عبر `Any`.
- **سطحي.** الكائن أو المصفوفة داخل العرض يُعطى كما هو، ودواله ما تزال تغيّره.
- **ليس** ثباتًا عميقًا ولا أمانًا بين الخيوط. وتبقى `let` و `immut` و `const` على معناها.
- `keys()` و `items()` تعطيان مصفوفة جديدة كل مرة.

لحماية شيء من التغييرات اللاحقة أعطِ `copy()`، أو أنشئ العرض على نسخة.

## التصميم

الأنواع الثلاثة classes عامة عادية في المكتبة بحقل خاص. لم يُضف شيء إلى نظام الأنواع ولا المترجم ولا الـ
runtime ولا NIR (ما يزال الإصدار 5)، ولا علاقة لها بفاحص الاستعارة الخاص بالـ buffers المملوكة. ويعيد
الـ front end المكتوب بـ Nawa كتابة `[]` و `for ... in` إلى النداءات السابقة؛ والـ front end القديم المكتوب بـ
Rust لا يملكهما. ولا تتحول `Array` إلى عرض من تلقائها؛ اكتب
`new ReadOnlyArray of T(items)`.

## الكلفة المقاسة

مصفوفة من 1000 عدد، أفضل 7 مرات، Linux بمعالجين.

| ‏20,000 نداء لـ getter | VM | مبني |
| --- | ---: | ---: |
| يعيد `data.copy()` | ‏3.02 ثانية | ‏0.206 ثانية |
| يعيد عرضًا | ‏0.034 ثانية | ‏0.002 ثانية |
| يعيد المصفوفة نفسها | ‏0.028 ثانية | ‏0.001 ثانية |

| ‏3,000,000 قراءة | VM | مبني |
| --- | ---: | ---: |
| `view.get(i)` | ‏0.92 ثانية | ‏0.018 ثانية |
| `array[i]` | ‏0.52 ثانية | ‏0.018 ثانية |

العرض كائن صغير واحد. في البرامج المبنية لا تُقاس كلفة للقراءة عبره؛ وعلى الـ VM هو نداء method إضافي.
