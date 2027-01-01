# التمثيل الـ Native

[English](../en/NATIVE-REPRESENTATION.md) | [العربية](NATIVE-REPRESENTATION.md)

كيف تُمثَّل قيم NAWA Systems في البرنامج المبني (`nawa build`). الـ VM لا يملك هذه الأنواع.

## الأحجام على x86-64

| النوع | في السجلات والمتغيرات | null |
| --- | --- | --- |
| `Pointer of T` و `RawPointer` | ‏8 bytes: العنوان | — |
| `Pointer?` و `RawPointer?` | ‏8 bytes: نفس التمثيل | عنوان 0 |
| `Slice of T` | ‏16 byte: ‏`{data_pointer, length}` | — |
| `Slice? of T` | ‏16 byte: نفس التمثيل | `{0, 0}` |

- Slice فارغة صالحة: `data_pointer != 0` و `length == 0`، وهي ليست null.
- `data_pointer == 0` مع `length > 0` حالة غير صالحة، ولا توجد عملية تنتجها.
- `Memory.allocate of T(0)` يعطي Slice فارغة غير null.
- تمثيل الـ Slice **ليس** C ABI: لا تُمرَّر إلى C. مرّر `s.pointer()` و `s.length`.

## هوية النوع

في NIR يبقى النوع `obj Pointer of Int32` لا عددًا صحيحًا. ‏`Shape.unboxed` (‏1 مؤشر، ‏2 ‏Slice) هو ما يقول للـ backend أن يمثله بكلمات. ‏`record` يكتبه المستخدم باسم `RawPointer` يبقى object عاديًا.

## أين يُحجز object

لا حجز في: `read`/`write`، و `offset`، و `at`، و `pointer`، و `raw`، وفهرسة الـ Slice، والـ slicing، و `.address` و `.length`، والمقارنة، وتمرير القيم وإرجاعها.

يُعلَّب (boxing) في `record` عند الحدود التي تحتاج object:

- عنصر في `Array` أو `List` أو `Map`، و `Tuple`، و closure.
- `Any`.
- حقل class أو record أو struct (تمثيل **مرحلي**: القراءة لا تحجز، والكتابة تحجز).
- الطباعة وتحويله لنص.

null يبقى مرجعًا فارغًا ولا يُحجز له شيء. هذا التعليب ليس الحل النهائي للمصفوفات العددية: انظر [ARRAYS](ARRAYS.md).

## سلامة الـ GC

الـ GC يجمع قبل أي حجز. لذلك كل object مُعلَّب يوضع في إحدى خانتي root في frame الدالة حتى يستلمه الـ runtime، وكل collection جديدة (`[..]` و `Map` و `Tuple` و closure) تصير root قبل وضع عناصرها. **لماذا خانتان تكفيان:** لا نداء runtime يأخذ أكثر من object مُعلَّبين مصنوعين له (مفتاح وقيمة في `Map`، وطرفا `assert a == b`)، ولكل منهما خانة صريحة. العنصر المضاف لـ collection أو tuple أو closure يصير ملكها بانتهاء النداء. والملفوف في `Any` (ومنه معاملات الدوال) يذهب لسجل له خانته الخاصة. ومعاملات الدوال من أنواعها لا تُعلَّب أصلًا.

‏`tests/native/values.nw` يمر بكل الحدود مع `NAWA_GC_STRESS` (جمع قبل كل حجز).

## ‏OwnedBuffer و View

- الكتلة خارج الـ GC: العدد وعرض العنصر وbytes (`src/owned.rs`). في البرنامج المبني الـ handle هو عنوانها، ويحمله object صغير يديره الـ GC.
- ‏`View` و `MutableView` ليس لهما تمثيل خاص: المعامل أو الاسم هو مرجع الـ object نفسه. لا حجز ولا نسخ، والمنع كله وقت الترجمة.

### تشخيص الملكية مع `--check-memory`

في هذا الوضع لا يكون handle البرنامج المبني عنوانًا: بل خانة ورقم دورة في الجدول نفسه الذي يستعمله الـ VM (`src/owned.rs`)، عبر دوال منفصلة `nawa_rt_checked_owned_*`. البناء العادي ينادي الدوال غير المفحوصة ولا يحوي شيئًا من هذا. انظر [OWNERSHIP](OWNERSHIP.md).

## القياس

حلقة 20 مليون لفة من `at` و slicing و `offset`، على Linux x86-64:

| | الوقت | دورات GC |
| --- | --- | --- |
| قبل (object لكل قيمة) | ‏3.0–3.6 ث | 247 |
| بعد | ‏0.3–0.4 ث | 0 |

## حدود معروفة

- الأحجام والمحاذاة ونوعا العنوان والـ Slice في `selfhost/Target.nw`، والـ target الوحيد x86-64. تعليمات `Llvm.nw` ما زالت تكتب `i64` للعنوان، و `selfhost/Pointers.nw` يحسبه بنوع `Int`.

## مراجعة كل أماكن الـ boxing

الجامع يعمل فقط عند حجز object (أو عند تجاوز حد الذاكرة بعد إضافة عنصر، وعندها يثبّت الـ runtime
الـ collection التي تكبر)، ولا يحرك شيئًا. لذلك السؤال في كل مكان: **هل يحدث حجز بين صنع الـ object وبين أن يمسكه شيء يراه الجامع؟** هذه كل الأماكن التي تنادي `box` في `selfhost/Llvm.nw`:

| المكان | ما يحدث بعد الـ box | ما يمسكه |
| --- | --- | --- |
| `pass`: ‏`add` لـ Array/List، و `contains`، و `Map.has`/`remove`، وعناصر tuple و closure | نداء runtime واحد يأخذه | ‏`%bx0` حتى النداء، ثم الـ collection نفسها. الـ collection الجديدة تُمسك فور صنعها (`hold`)، والموجودة في متغير له مكانه |
| `setMap` | قيمة بعد مفتاح قد يكون object | المفتاح في `%bx0` والقيمة في `%bx1`. (المؤشر ممنوع مفتاحًا) |
| `assert a == b` عند الفشل | قيمتان ثم نداء يكتبهما (ويحجز نصوصًا) | ‏`%bx0` و `%bx1` |
| `wrap` إلى `Any` أو interface | النتيجة في register | ‏`%bx0` ثم مكان الـ register في الـ frame. لا حجز بينهما |
| كتابة field | ‏`store` مباشرة في الـ object | الـ object (register ممسوك) |
| `echo!` و التحويل إلى نص و `"${p}"` و `Decimal.toFixed` | ‏`nawa_rt_show` يقرأ الـ object ويبني النص | ‏`%bx0` طوال النداء |

**Invariant:** كل argument لـ `nawa_rt_show` هو GC root طوال النداء: إما register مرجعي له مكانه في الـ frame، أو object صُنع للطباعة فقط فيوضع في `%bx0` قبل النداء (`heldToShow` في `selfhost/Llvm.nw`). فلا يعتمد الأمان على متى يحجز الـ runtime. الـ backend القديم بـ Rust (Stage 0) لا يعرف المؤشرات، ويعتمد في `Decimal.toFixed` على أن `show` يقرأ قبل أن يحجز.

المكانان كافيان لأن لا يوجد نداء runtime يأخذ أكثر من قيمتين مُعلَّبتين: كل ما يأخذ أكثر (نداء دالة بعدة معاملات `Any`) يمر بـ `wrap`، ولكل منها register خاص.

**طبيعة هذا الإثبات:** حجة على الكود المكتوب، لا إثبات formal، ولا يفحصها المترجم آليًا. ‏`tests/native/roots.nw` يمر على كل صف في الجدول تحت `NAWA_GC_STRESS`. أي استدعاء جديد لـ `box` يجب أن يضاف للجدول وللاختبار.

## الـ foreign slices والـ buffers المعارة

`ForeignSlice of T` هي نفس كلمتي `Slice of T` (العنوان والطول)، ويختلف نوعها فقط. ‏NIR لم يتغير (الإصدار 5).
عناصر `OwnedBuffer` محفوظة في كلمات 64-bit، فعنوانها محاذى لكل نوع عنصر؛ والـ buffer الفارغ عنوانه محاذى
وليس null.
