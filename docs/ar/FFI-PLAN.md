# ‏FFI المرحلة 1: خطة التنفيذ والاختبار

[English](../en/FFI-PLAN.md) | [العربية](FFI-PLAN.md)

**مقترح، غير معتمد.** التصميم: [‏FFI RFC](FFI-RFC.md) و [‏C ABI](FFI-ABI.md).

## 1. المراحل

تنتهي كل واحدة باختبارات على Linux و Windows ومراجعة.

| المرحلة | المحتوى |
| --- | --- |
| 1.0 | إصلاح العيوب 1 و 3 و 5 و 6؛ ووضع الفحص يقبل الذاكرة الأجنبية (العيب 2) |
| 1.1 | نصوص `Nawa.FFI`: الأطوال و `cString` و UTF-16 والتحويل العكسي و `FfiError` |
| 1.2 | `FFI.slice of T(pointer, length)` |
| 1.3 | تخزين `OwnedBuffer` محاذى (العيب 4)، ثم `view.pointer()` لمعاملات `external` |

## 2. المكونات التي ستتغير

| المكون | التغيير |
| --- | --- |
| `lib/Nawa/FFI.nw` | جديد: الدوال العامة و `FfiError` |
| `selfhost/Pointers.nw` | `FFI.slice`؛ و natives لنسخ الـ bytes |
| `selfhost/Owned.nw` | السماح بـ `view.pointer()` في معامل `external` فقط |
| `selfhost/Llvm.nw` | `signext` لـ `char`؛ فحص `Char`؛ الـ natives الجديدة |
| `selfhost/Loader.nw` و `src/loader.rs` | قائمة ملفات المكتبة |
| `selfhost/Report.nw` و `Checker.nw` | العيبان 5 و 6 |
| `runtime/native.rs` | bytes الحراسة، والعناوين والـ slices الأجنبية |
| `runtime/lib.rs` | تحويل UTF-8 و UTF-16 وفحصهما |
| `src/owned.rs` | تخزين محاذى |
| الـ VM وصيغة NIR والـ parser | بلا تغيير |

## 3. مصفوفة الاختبار

كل صف يعمل native مع fixture ‏C صغير، وأيضًا مع `--check-memory` و `NAWA_GC_STRESS`.

| الحالة | المتوقع |
| --- | --- |
| فارغ و ASCII وعربي و emoji وعلامات مركبة: إلى C وعودة | نص مطابق، وعدد bytes عند C يساوي `utf8Length` |
| ‏U+0000 داخل النص مع `cString` | `FfiError`؛ و `utf8` يمرر كل الـ bytes |
| ‏UTF-8 غير صالح، نصف surrogate، لا terminator خلال الحد | `FfiError` |
| ‏`Pointer?` بقيمة null و `""` | يبقيان مختلفين |
| نص 100 MB؛ وتجاوز `Memory.limit` | يتحول؛ خطأ واضح بلا تسريب |
| ‏C يكتب في buffer قابل للتعديل؛ ويبلغ طولًا أكبر من اللازم | التغيير ظاهر؛ خطأ slicing |
| حجز أجنبي: قراءة وتحرير المكتبة؛ و `Memory.free` له | يعمل؛ خطأ |
| ذاكرة أجنبية تحت `--check-memory` | لا بلاغ كاذب |
| ‏use after free وتجاوز في NAWA تحت `--check-memory` | ما زالا يُبلغان |
| ‏`FFI.slice` بطول سالب أو فيض أو عدم محاذاة | خطأ |
| مؤشر `OwnedBuffer` في متغير، أو معاد، أو على الـ VM | مرفوض |
| ‏move أو استعارة mutable ثانية أثناء الإعارة | مرفوض |
| ‏throw بين الحجز والتحرير | `defer` يحرر |
| ‏`char` من 0x80 إلى 0xFF؛ و `Char` غير صالح من C | قيمة صحيحة؛ خطأ |
| دوال مغلِّفة بأحجام `long` في Windows | صحيحة |
| ‏`external` على الـ VM والـ REPL | الرسالة الحالية |

## 4. القياسات

وسيط 9 مرات مع المدى، قبل وبعد: تحويل 100 بايت و 1 MB في الاتجاهين؛ حلقة فهرسة `FFI.slice` مقابل
`p.offset(i).read()`؛ بناء مفحوص مع bytes الحراسة (وقت وذاكرة)؛ وحجم برنامج لا يستعمل FFI (يجب ألا يكبر بشكل
ملحوظ).

## 5. المؤجل

‏Export و object files ومكتبات static و shared، و callbacks و variadics و struct بالقيمة و C++ ABI والتحميل وقت
التشغيل و freestanding و linker أو backend خاص و NIR النسخة 6 و reborrowing.

## 6. قرارات للمالك

| # | القرار | التوصية |
| --- | --- | --- |
| 1 | إصلاح بنود الفحص السبعة قبل الميزات الجديدة (البند 7 يبقى موثقًا) | نعم، كمرحلة 1.0 |
| 2 | نصوص C كـ slices، بلا نوع `CString` | نعم |
| 3 | `FfiError` بدل `null` للتحويلات المرفوضة | نعم |
| 4 | إضافة `FFI.slice of T` | نعم |
| 5 | `view.pointer()` كمعامل `external` فقط | نعم |
| 6 | وضع الفحص: العناوين المجهولة تمر، و bytes حراسة بدلها | نعم، مع خسارة بلاغات المؤشر العشوائي |
| 7 | لا أنواع C تعتمد على المنصة الآن | نعم |
| 8 | ‏syntax لإعادة تسمية الرموز | لاحقًا |
