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
| `ReadOnlyArray of T` | `length` و `get(i)` و `contains(x)` و `copy()` |
| `ReadOnlyMap of (K, V)` | `length` و `has(k)` و `get(k)` (نوعها `V?`) و `keys()` و `copy()` |
| `ReadOnlySet of T` | `length` و `contains(x)` و `items()` و `copy()` |

## المضمون وغير المضمون

- **لا نسخ** عند إنشاء العرض: إنه ينظر إلى المجموعة نفسها. ومن يحتفظ بتلك المجموعة يستطيع تغييرها، فيظهر
  التغيير في العرض. ليست قيمة مجمَّدة.
- **لا طريق للعودة.** العرض ليس `Array`: لا يُفهرس بـ `[]`، ولا يُغيَّر، ولا يُعطى حيث يُنتظر `Array`، ولا يُفكَّك
  عبر `Any`.
- **سطحي.** الكائن أو المصفوفة داخل العرض يُعطى كما هو، ودواله ما تزال تغيّره.
- **ليس** ثباتًا عميقًا ولا أمانًا بين الخيوط. وتبقى `let` و `immut` و `const` على معناها.
- `keys()` و `items()` تعطيان مصفوفة جديدة كل مرة.

لحماية شيء من التغييرات اللاحقة أعطِ `copy()`، أو أنشئ العرض على نسخة.

## التصميم

الأنواع الثلاثة classes عامة عادية في المكتبة بحقل خاص. لم يُضف شيء إلى نظام الأنواع ولا المترجم ولا الـ
runtime ولا NIR (ما يزال الإصدار 5)، ولا علاقة لها بفاحص الاستعارة الخاص بالـ buffers المملوكة. والثمن أن
العرض بلا `[]` وبلا `for ... in`: استخدم `get` مع index. ولا تتحول `Array` إلى عرض من تلقائها؛ اكتب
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
