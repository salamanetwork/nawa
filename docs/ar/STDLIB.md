# المكتبة القياسية والمنظومة

[English](../en/STDLIB.md) | [العربية](STDLIB.md)

## ثلاث طبقات

| الطبقة | ما هي | أين |
| --- | --- | --- |
| مبنية | الأنواع الأساسية والنصوص والمجموعات و `Console` و `Memory` و `Result` | `lib/Nawa/Core.nw` وتُحمَّل دائمًا |
| مكتبة `Nawa.*` | الوحدات تحت، وتأتي مع المترجم | `lib/Nawa` |
| مشاريع منفصلة | NAWA Standard Library و NDL وسجل الحزم | repositories أخرى، في بدايتها وغير عامة |

الدالة المعلّمة `native` في `lib/Nawa` ينفذها الـ runtime (بـ Rust). مكتبات الطرف الثالث ملفات `.nw` عادية تنسخها بجوار برنامجك: **لا يوجد مدير حزم**. مكتبات C تُستعمل بـ `external function` و `--link` ([Systems](SYSTEMS.md)).

## الوحدات

‏`Nawa.` محجوزة للمكتبة المرفقة، والأسماء غير الموجودة في الجدول غير منفذة بعد.

| الـ import | المحتوى |
| --- | --- |
| `Nawa.IO` | `echo!` |
| `Nawa.Math` | `Math.abs` `min` `max` `sqrt` `approxEqual` `sin` `cos` `tan` `asin` `acos` `atan` `atan2` `isNaN` `isInfinite` `isFinite` `checkedAdd` `checkedSub` `checkedMul` `checkedDiv` `checkedNeg` `checkedToInt` |
| `Nawa.File` | `File.read` `write` `append` `lines` `readBytes` `writeBytes` `exists` `delete` |
| `Nawa.Directory` | `Directory.list` `create` `delete` (الفارغ فقط) `exists` |
| `Nawa.Path` | `Path.join` `name` `stem` `extension` `parent` |
| `Nawa.Process` | `Process.run(program, args, timeout)` |
| `Nawa.Env` | `Env.get` `exit` |
| `Nawa.Time` | `Time.now` `sleep` |
| `Nawa.Random` | `Random(seed)` و `between` و `shuffle` (ليست للأسرار) |
| `Nawa.Text` | `StringBuilder` |
| `Nawa.Json` | `Json.parse` و `write` و `pretty` و `Serializable` |
| `Nawa.Event` | `Event of T` |
| `Nawa.FFI` | النصوص من وإلى C، و `FFI.slice`، و `FfiError` (للبرامج المبنية) |
| `Nawa.ReadOnly` | [عروض للقراءة فقط](READ-ONLY.md) للمصفوفات والـ maps والمجموعات |
| `Nawa.Types.*` | الأنواع المحددة الحجم (`Byte` و `Int32` و `Float32` ...) |

بلا import: ‏`Console.writeLine` / `readLine` / `error`، و `Memory.collect` / `used` / `owned` / `limit`، ودوال النصوص والمصفوفات، و `Set of T`، و `Result of T`، و `Channel` و `spawn` و `Scheduler`.

‏`Decimal` نوع مبني. دوال الملفات تبلغ عن الفشل بـ `null` أو `false` ولا ترمي. الأمثلة في [الدليل](GUIDE.md#18-المكتبة-القياسية).

لكل التواقيع اقرأ المصادر في `lib/Nawa`: لا يوجد مرجع مولّد بعد. وتُوثَّق تعريفات المكتبات الجديدة بـ `///` كما تنص
[تعليقات التوثيق](DOCUMENTATION-COMMENTS.md).

### تفاصيل Math

- الزوايا بالـ radians. و `sqrt` لعدد سالب و `asin` / `acos` خارج -1 إلى 1 توقف البرنامج. و `sin` و `tan`
  و `atan` و `atan2` تحفظ إشارة الصفر. وما يدخل NaN يخرج NaN.
- النتائج من مكتبة الرياضيات في المنصة: قارنها بـ `approxEqual` لا بـ `==`.
- دوال `checked...` تعطي `null` حيث كان العامل العادي سيوقف البرنامج (overflow، قسمة على 0، `Float` لا
  يحمله `Int`): ‏`Math.checkedAdd(a, b) ?? 0`. والعوامل العادية لم تتغير. وهي لـ `Int`، وفي الـ front end
  المكتوب بـ Nawa.
- لا يوجد نوع أعداد كبيرة؛ هذا عمل مستقبلي.

## Nawa.FFI

للبرامج المبنية. ‏`Byte` و `Word` يحتاجان `import Nawa.Types.*;`. السلوك واحد على Linux و Windows. الـ VM يرفض
البرنامج الذي يستعملها. انظر [Systems](SYSTEMS.md#6-النصوص-في-الاتجاهين).

| الدالة | المعاملات والناتج | الملكية والعمر | الأخطاء | `unsafe` |
| --- | --- | --- | --- | --- |
| `FFI.utf8Length(text)` | من `String` إلى عدد bytes في UTF-8 بلا terminator | لا حجز | لا شيء | لا |
| `FFI.utf8(text)` | `Slice of Byte` بلا terminator؛ U+0000 تبقى | محجوزة: `Memory.free` | نفاد الذاكرة قاتل | نعم |
| `FFI.cString(text)` | `Slice of Byte`، ‏UTF-8 ثم 0 | محجوزة: `Memory.free` | `FfiError` مع U+0000 | نعم |
| `FFI.utf16CString(text)` | `Slice of Word`، ‏UTF-16 ثم 0 | محجوزة: `Memory.free` | `FfiError` مع U+0000 | نعم |
| `FFI.textFromUtf8(data)` | كل `Slice of Byte` إلى `String` جديد | `data` تبقى لك | `FfiError`: ليست UTF-8 | نعم |
| `FFI.textFromForeignUtf8(f)` | كل `ForeignSlice of Byte` إلى `String` جديد، مع إبقاء U+0000 | تنسخ ولا تحرر | `FfiError`: ليست UTF-8 | نعم |
| `FFI.textFromCString(p, limit)` | `Pointer of Byte`، على الأكثر `limit` بايت ضمنها الـ 0 | تنسخ ولا تحرر | `FfiError`: لا 0، أو ليست UTF-8، أو حد سالب | نعم |
| `FFI.textFromUtf16CString(p, limit)` | مثلها لـ `Pointer of Word`؛ الحد بوحدات الترميز | تنسخ ولا تحرر | `FfiError`: لا 0، أو surrogate منفرد، أو حد سالب | نعم |
| `FFI.slice of T(p, length)` | من `Pointer of T` وعدد إلى `ForeignSlice of T` | لا تملك؛ ذاكرة C يجب أن تعيش أطول منها | طول أو محاذاة خاطئة، أو ذاكرة NAWA نفسها: قاتل | نعم |

- `FfiError` ترث `Error`، وتبلغ عن التحويلات المرفوضة فقط.
- عنوان أو طول خاطئ سلوك غير معرف في البناء العادي.
- عمليات `ForeignSlice` في [Systems](SYSTEMS.md#7-ذاكرة-يملكها-c).

```
import Nawa.FFI;
external function strlen(text as Pointer of Byte) as Int;

unsafe function lengthInC(text as String) as Int throws FfiError
    var made = FFI.cString(text);
    defer Memory.free(made);
    return strlen(made.pointer());
end
```

برنامج كامل: `examples/systems/ffi.nw`.
