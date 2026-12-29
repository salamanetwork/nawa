# التمثيل الـ Native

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

## القياس

حلقة 20 مليون لفة من `at` و slicing و `offset`، على Linux x86-64:

| | الوقت | دورات GC |
| --- | --- | --- |
| قبل (object لكل قيمة) | ‏3.0–3.6 ث | 247 |
| بعد | ‏0.3–0.4 ث | 0 |

## حدود معروفة

- الأحجام والمحاذاة ونوعا العنوان والـ Slice في `selfhost/Target.nw`، والـ target الوحيد x86-64. تعليمات `Llvm.nw` ما زالت تكتب `i64` للعنوان، و `selfhost/Pointers.nw` يحسبه بنوع `Int`.
