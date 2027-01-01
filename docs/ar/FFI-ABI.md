# ‏NAWA C ABI (مواصفة أولية)

[English](../en/FFI-ABI.md) | [العربية](FFI-ABI.md)

**منفذ** يصف المترجم اليوم. **مقترح** غير مبني وغير معتمد. ‏C هو الأساس الوحيد. ‏C++ يُوصل إليه بدوال تغليف
`extern "C"`، ولا دعم لأي C++ ABI.

## 1. الأهداف

| الهدف | الـ ABI | الحالة |
| --- | --- | --- |
| x86-64 Linux | System V | منفذ ومختبر في CI |
| x86-64 Windows (MSVC) | Microsoft x64 | منفذ ومختبر في CI |
| أي شيء آخر | | غير مدعوم؛ لا cross compiling |

‏calling convention هو اتفاق C للمنصة، يطبقه clang على الـ IR الذي تكتبه NAWA. الـ IR لا يسمي target: يبني clang
للجهاز الذي يعمل عليه.

## 2. الأنواع (منفذ)

| NAWA | C | الحجم = المحاذاة | LLVM | المد |
| --- | --- | --- | --- | --- |
| `Int8` | `int8_t` | 1 | `i8` | بالإشارة |
| `Byte` | `uint8_t` | 1 | `i8` | بالأصفار |
| `Short` | `int16_t` | 2 | `i16` | بالإشارة |
| `Word` | `uint16_t` | 2 | `i16` | بالأصفار |
| `Int32` | `int32_t` و `int` في C | 4 | `i32` | |
| `UnsignedInteger32` | `uint32_t` | 4 | `i32` | |
| `Int` | `int64_t` | 8 | `i64` | |
| `UnsignedInteger64` | `uint64_t` و `size_t` | 8 | `i64` | |
| `Bool` | `bool` | 1 | `i1` | بالأصفار |
| `AnsiCharacter` | `char` | 1 | `i8` | بالإشارة |
| `WideCharacter` | `char16_t` و `wchar_t` في Windows | 2 | `i16` | بالأصفار |
| `Char` | `char32_t` و `wchar_t` في Linux | 4 | `i32` | |
| `Float32` | `float` | 4 | `float` | IEEE 754 |
| `Float` | `double` | 8 | `double` | IEEE 754 |
| `Pointer` و `RawPointer` | مؤشر | 8 | `ptr` | |
| بلا نتيجة | `void` | | `void` | |

- **‏`long` في C** ‏8 bytes على Linux و 4 على Windows، وليس له نوع NAWA: استعمل دالة C مغلِّفة بأحجام ثابتة. وكذلك
  أي نوع آخر يختلف بالمنصة.
- ‏`Bool` في ذاكرة native يجب أن يحمل 0 أو 1.
- ‏`Char` يجب أن يكون Unicode scalar value. القادم من C أو من ذاكرة native يُفحص، والخاطئ قاتل.

على Linux ‏(System V) المنادي هو الذي يمد القيم الضيقة. اتفاق Windows x64 لا يطلب ذلك، و clang يعلّم القليل منها
هناك؛ ‏NAWA تكتب نفس العلامات على الاثنين، وهذا غير ضار.

## 3. الـ records والمؤشرات و null

- ‏`native record` بترتيب حقول C ومحاذاة طبيعية و padding في النهاية؛ لا packing ولا محاذاة صريحة ولا unions ولا
  bit fields ولا مصفوفات ثابتة.
- يعبر الحد بالمؤشر فقط. بالقيمة: غير مدعوم.
- ‏`Pointer of T` لا يكون null أبدًا؛ و `Pointer? of T` قد يكون. ‏NULL يعود في نوع غير nullable يوقف البرنامج
  بخطأ. **المعامل** غير nullable تضمنه أنواع NAWA؛ ولا تعبير عن `const`.
- ‏`Slice` و `String` ليسا نوعين في C.

## 4. الرموز والربط

- الرمز هو اسم دالة NAWA كما هو. ‏`main` والأسماء التي تبدأ بـ `nawa` محجوزة.
- رمز ليس اسمًا صالحًا في NAWA لا يمكن ربطه. تعريف واحد لكل برنامج.
- المكتبات تُعطى وقت البناء بـ `--link`، ‏static أو shared كما يفعل linker النظام. لا تحميل وقت التشغيل.
- **مفتوح:** ربط رمز باسم آخر يحتاج attribute: ‏syntax جديد، غير مقترح هنا.

## 5. الأخطاء عند الحد

- ‏C يبلغ عن الأخطاء بنتائجه؛ ‏NAWA لا تقرأ `errno` ولا `GetLastError` (استعمل دالة مغلِّفة).
- ‏C++ exception أو `longjmp` عبر frames ‏NAWA سلوك غير معرف: تُتخطى جذور الـ GC و `defer`. على المغلِّف التقاط كل
  شيء.
- لا يدخل خطأ NAWA إلى C: الـ [callback](FFI-CALLBACKS-RFC.md) لا تقول `throws`، و [الـ export](#9-الـ-exports-المرحلة-2) لا يقول `throws`. وخطأ قاتل داخل دالة مصدَّرة ينهي عملية الـ host.
- ‏`Env.exit` والأخطاء القاتلة و `exit` في C تنهي العملية بلا تنظيف الطرف الآخر.
- ‏buffer الـ `stdout` في C منفصل عن مخرجات NAWA؛ وقد يختلف ترتيبهما.

## 6. الـ VM و native

الـ VM والـ REPL والواجهة القديمة ترفض `external` والأنواع native وذاكرة `unsafe`. لا خطة لمحاكاة استدعاءات C على
الـ VM. ‏`OwnedBuffer` يعمل على الاثنين، لكن إعارته لـ C للـ native فقط.

## 7. الدوال variadic

غير مدعومة. تعريف إحداها بمعاملات ثابتة مقبول اليوم وقد يعمل لبعض أنواع المعاملات؛ وليس صحيحًا على كل ABI ولا يجوز
الاعتماد عليه.

## 8. ما أضافته المرحلة 1

يُمرر `AnsiCharacter` كما يُمرر `char` في C على الهدفين (موقّع على كليهما؛ لا تفترض ذلك لمنصات أخرى: عرّف `signed char`
أو `unsigned char`، أي `Int8` أو `Byte`، عندما يهم). وعبارة «مثل `char` في C» تخص البناء المُختبَر: Clang
بخياراته الافتراضية لـ x86-64 على Linux وعلى Windows (MSVC). خيار مثل `-funsigned-char` أو `/J` يغير C لا NAWA.
ويُفحص `Char` و `WideCharacter` القادمان من C: الـ `WideCharacter` حرف واحد، فالـ surrogate القادم من C خطأ قاتل.
هو لا يحمل وحدات UTF-16؛ صرّح عنها بـ `Word`. واختبارات الـ layout والقيم تقارن مع C على النظامين، أما اختبار
extension attributes مقابل Clang فيطلب أقل على Windows لأن Clang يكتب القليل منها هناك. و `ForeignSlice`
عبر `FFI.slice`؛ و `view.pointer()` من `MutableView` كمعامل `external`.

## 9. الـ exports (المرحلة 2)

[مكتبات C](EXPORTS-RFC.md) تستخدم الأنواع والاصطلاحات أعلاه في الاتجاه العكسي. الـ argument الضيق القادم من C
يُوسَّع داخل الغلاف مهما كانت بتاته العليا؛ والنتيجة الضيقة تُمدَّد كما تطلب C على المنصة. ‏arguments من نوع
`WideCharacter` و `Char` تُفحص. ‏NULL لمؤشر غير nullable خطأ قاتل. الرمز هو اسم الدالة أو نص `@export("...")`.
