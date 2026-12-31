# ‏FFI المرحلة 1: نصوص C والـ buffers والملكية (RFC)

[English](../en/FFI-RFC.md) | [العربية](FFI-RFC.md)

**الحالة: مقترح، غير معتمد.** الأقسام الموصوفة بأنها *منفذة* تصف المترجم عند commit `814f71b`، وكل ما عدا ذلك
اقتراح لا ينفذه أي كود. المرافقان: [‏C ABI](FFI-ABI.md) و [خطة التنفيذ والاختبار](FFI-PLAN.md).

## 1. فحص الموجود

رُوجع على الكود وبرامج صغيرة على Linux x86-64.

| المجال | الحالة | ملاحظات |
| --- | --- | --- |
| `external function`، والاستدعاء داخل `unsafe` فقط | منفذ | واجهة NAWA، للبرامج المبنية فقط؛ الـ VM يرفض برسالة |
| الـ symbols | منفذ بحدود | اسم NAWA هو رمز C؛ تعريف واحد لكل برنامج؛ لا إعادة تسمية |
| `--link` (‏`nawa build` و `nawac`) | منفذ | الملف كما هو، والاسم `-l<name>`؛ الرمز الناقص خطأ من clang |
| الأعداد و `Bool` و `Char` | منفذ | انظر [الـ ABI](FFI-ABI.md)؛ لا يوجد C `long` |
| `Pointer` و `Pointer?` و `RawPointer` و `Slice` | منفذ | الـ slice لا يعبر إلى C |
| `native record` | منفذ | بالمؤشر فقط؛ تخطيطه مقارن مع C على Linux و Windows |
| `String` | managed فقط | ‏UTF-8 داخل الـ runtime، بلا terminator، وعنوانه لا يخرج أبدًا؛ لا عرض bytes ولا تحويل |
| `OwnedBuffer` و `View` و `MutableView` | منفذ | لا يمكن أخذ أي مؤشر منه، فلا يصل إلى C |
| الـ GC والذاكرة اليدوية | منفذ | الـ GC لا ينظر داخل الذاكرة اليدوية؛ لا pinning |
| ‏slice فوق ذاكرة من C (مؤشر وطول) | **ناقص** | فقط `p.offset(i).read()` بلا فحص |
| الاختبارات | جزئية | `tests/native/ffi.nw` و `ffi.c`: أعداد ومؤشرات records ومؤشر nullable |

### عيوب كشفها الفحص (لم تتغير في خطوة التصميم)

1. **معاملات `AnsiCharacter` لا تُمد بالإشارة.** ‏`char` في C موقّع على x86-64، لكن الاستدعاء يكتب `i8 zeroext` بينما المطلوب
   `signext`. دالة C ‏`int widen(char c)` تستقبل 233 لا -23 للبايت 0xE9 (شوهد على Linux، ولم يُجرب على Windows).
2. **‏`--check-memory` يرفض كل قراءة لذاكرة يملكها C**: "1 bytes at this address are not inside allocated
   memory". برنامج صحيح يقرأ نصًا أعاده C يفشل تحت الفحص.
3. **‏`Char` القادم من C أو من ذاكرة native لا يُفحص**: ‏0x110000 يصبح `Char` يحمله الكود الآمن. ونصف surrogate من
   `WideCharacter` يصبح U+FFFD بصمت.
4. **تخزين `OwnedBuffer` متجه bytes**، فالمحاذاة المضمونة 1 فقط. يجب إصلاحها قبل إعطاء عنوانه لـ C.
5. تعريف `external` مرتين يُبلَّغ بأنه "line 4100000004": موضع داخلي يتسرب.
6. ‏`external` يعيد `Int32` بدون `import Nawa.Types.*` تقول رسالته "cannot give Int32 back" بدل ذكر الـ import
   الناقص.
7. تعريف لا يطابق دالة C يُقبل (‏`malloc` بصيغة `(Int32) as Int32` يُبنى ويطبع قمامة). هذا من طبيعة C ويبقى
   سلوكًا غير معرف.

## 2. المبادئ

- لا keyword ولا syntax جديد. العمليات الجديدة دوال مكتبة في `Nawa.FFI`، ولا يضيف المترجم والـ runtime إلا ما لا
  تستطيع المكتبة كتابته.
- كل حجز ونسخ استدعاء ظاهر. لا معامل `String` أو `Slice` يتحول من تلقاء نفسه.
- لا قص ولا استبدال صامت.
- ‏NAWA لا تحرر أبدًا ما لم تحجزه.
- ‏`external` و `unsafe` يبقيان حد الثقة.

## 3. نصوص C

### التمثيل

نص C هو `Slice of Byte` (أو `Slice of WideCharacter`) آخر عنصر فيه 0، في الذاكرة اليدوية. لا نوع جديدًا في
المرحلة 1: الـ slice عنده أصلًا حدود و `Memory.free` و `--check-memory`.

```nawa fragment
import Nawa.FFI;

var name = FFI.cString("مرحبا");        // يحجز، UTF-8، وينتهي بـ 0
defer Memory.free(name);
unsafe
    c_greet(name.pointer());
end
```

| العملية المقترحة | النتيجة | ترفض |
| --- | --- | --- |
| `FFI.utf8Length(s)` | عدد bytes ‏`s` في UTF-8 | |
| `FFI.utf8(s)` | `Slice of Byte` بلا terminator | |
| `FFI.cString(s)` | `Slice of Byte` مع terminator | NUL داخل `s` |
| `FFI.utf16CString(s)` | `Slice of WideCharacter` مع terminator | NUL داخل `s` |
| `FFI.textFromUtf8(slice)` | `String` من الـ slice كله | UTF-8 غير صالح |
| `FFI.textFromCString(p, limit)` | `String` حتى أول 0 | لا 0 خلال `limit` بايت؛ UTF-8 غير صالح |
| `FFI.textFromUtf16CString(p, limit)` | `String` | لا 0 خلال `limit`؛ نصف surrogate |

الفشل `FfiError`، خطأ يمكن التقاطه. و `limit` إلزامي: لا بحث بلا حدود.

### القواعد

- **الأطوال.** ‏`String.length` يعد الحروف، و `utf8Length` يعد الـ bytes، و slice الـ `cString` أطول من الأخير
  بواحد. لا يُفترض تساوي أي منها.
- **‏NUL.** قد يحوي `String` ‏U+0000. تحويله إلى نص C خطأ؛ و `utf8` مع طول صريح يمرره.
- **الفارغ و NULL.** ‏`""` مؤشر صالح إلى 0 واحد. و NULL هو `Pointer?` قيمته `null`. لا يتحول أحدهما إلى الآخر.
- **التعديل.** ليس في NAWA مؤشر `const`. التحويل نسخة، فكتابة C فيها لا تغير `String`. الكتابة بعد نهاية الـ slice
  سلوك غير معرف. ولـ `char *` يملؤه C: احجز السعة، ومرر المؤشر والسعة، وحوّل الطول الذي يبلغه C.
- **الاستعارة.** ‏`String` لا يُعار لـ C أبدًا: ليس له terminator، وعنوانه ليس من وعود الـ runtime. التحويلات
  تنسخ دائمًا، فلا يحتاج الـ GC إلى pinning ولا rooting إضافي.
- **المؤقتات.** لا يصنع المترجم أيًا منها. يعيش الـ slice حتى `Memory.free`.
- **المؤشرات المحتفظ بها.** إذا احتفظ C بالمؤشر فلا يحرر البرنامج الـ slice حتى تقول المكتبة إنها نسيته. المترجم لا
  يستطيع فحص ذلك.
- **النصوص المعادة.** ‏`textFromCString` ينسخ ولا يحرر. من يحرر نص C مكتوب في وثائق المكتبة؛ عرّف دالة التحرير
  `external` واستعمل `defer`.
- **الترميزات.** ‏UTF-8 و UTF-16 (دوال Windows ‏`W`) فقط. صفحات ترميز "ANSI" في Windows لا تُحول؛ ويبقى
  `AnsiCharacter` بايتًا خامًا.

### البدائل المدروسة

| البديل | لماذا ليس في المرحلة 1 |
| --- | --- |
| قبول `String` في `external` مع مؤقت خفي | حجز خفي؛ عمر غير واضح إذا احتفظ C به |
| class اسمه `CString` | نوع مالك ثان بلا تتبع؛ لا يضيف كثيرًا على الـ slice |
| `owned CString` يتتبعه فاحص الملكية | يغير الفاحص المعتمد؛ يُعاد النظر بعد المرحلة 1 |
| `FFI.withCString(s, action)` | مريح، ويمكن كتابته لاحقًا كدالة مكتبة فوق هذا |

## 4. الـ buffers والملكية

### أربعة أنواع من الذاكرة

| النوع | يصنعه | يحرره | حماية المترجم |
| --- | --- | --- | --- |
| يدوية لـ NAWA | `Memory.allocate` و `FFI.cString` | `Memory.free` | الحدود فقط |
| متتبعة لـ NAWA | `owned Buffer` | المالك تلقائيًا | قواعد الملكية والاستعارة |
| أجنبية | C | دالة تحرير المكتبة نفسها | لا شيء |
| معارة لـ C | أحد الأولين، خلال استدعاء | تبقى لـ NAWA | لا شيء على ما يفعله C |

الملكية لا تعبر الحد من تلقاء نفسها. **من NAWA إلى C:** ينسخ C ما يريد الاحتفاظ به؛ وإعطاء C كتلة ليحررها غير
مدعوم لأنه لا يصل إلى allocator ‏NAWA. **من C إلى NAWA:** إما الاحتفاظ بالمؤشر واستدعاء دالة تحرير المكتبة في
`defer`، أو النسخ إلى ذاكرة NAWA وتحرير الأصل فورًا. ويبقى `move` لـ `OwnedBuffer` إلى `external` مرفوضًا.

### مؤشر وطول من الخارج

```nawa fragment
external function lib_data(length as Pointer of Int) as Pointer? of Byte;
external function lib_free(data as Pointer of Byte);

unsafe
    var length = Memory.allocate of Int(1);
    defer Memory.free(length);
    var data = lib_data(length.pointer());
    if data != null then
        defer lib_free(data);
        var view = FFI.slice of Byte(data, length[0]);   // مقترح
        var text = FFI.textFromUtf8(view);
    end
end
```

‏`FFI.slice of T(pointer, length)` هي عملية المترجم الجديدة الوحيدة. تحتاج `unsafe`، وتتأكد أن `length` غير سالب،
وأن `length * size` لا يفيض، وأن العنوان محاذى، ثم تعطي `Slice` مفحوص الحدود. لا تستطيع التأكد أن الذاكرة بهذا
الطول فعلًا. ولا تملك شيئًا: `Memory.free` لها خطأ وقت التشغيل. المؤشر null مع طول 0 يعالجه فحص `?` عند المستدعي؛
‏NAWA لا تخترع له slice.

### إعارة OwnedBuffer لـ C

المقترح: `view.pointer()` على `View` أو `MutableView`، **مكتوبًا مباشرة كمعامل لاستدعاء `external` فقط**، داخل
`unsafe`.

```nawa fragment
var data = owned Buffer of Byte(4096);
borrow mut data as view
    unsafe
        var got = c_read(view.pointer(), view.length);
    end
end
```

بذلك لا يستطيع كود NAWA الآمن الاحتفاظ بالمؤشر بعد انتهاء الاستعارة. أما C فيستطيع، وهو سلوك غير معرف. ولا يمكن
كشف تمرير `View` إلى معامل C قابل للتعديل لأن NAWA بلا `const`: كتابة C خلاله تكسر قواعد الاستعارة وهي خطأ
المبرمج. والـ buffer بطول صفر يعطي مؤشرًا غير null لا تجوز قراءته.

### السعة والطول المهيأ

الحجوزات كلها مصفرة أو مملوءة، فلا جزء غير مهيأ. عندما يكتب C ‏`n` بايت في سعة، يأخذ البرنامج `buffer[0..<n]`؛
ويجب فحص `n` القادم من C مقابل السعة، والـ slicing يفعل ذلك.

### ‏use after free و double free

الحدود كما هي: يُكشفان مع `--check-memory` فقط، وما دامت الكتلة محتجزة. والذاكرة الأجنبية خارج الفحصين. التغيير
المطلوب للعيب 2: يسمح وضع الفحص بالعناوين المجهولة، ويظل يكشف كتل NAWA المحررة وتجاوز نهايتها، بوضع bytes حراسة
حول كل كتلة NAWA في هذا الوضع. الثمن: العنوان العشوائي البعيد عن أي كتلة لن يُبلَّغ عنه.

## 5. ما لا يستطيع المترجم حمايته

توقيع خاطئ؛ طول أو عمر لا يلتزم به C؛ احتفاظ C بمؤشر أو كتابته فيه؛ تحرير C لذاكرة NAWA؛ threads يصنعها C؛
exceptions أو `longjmp` عبر frames ‏NAWA؛ استدعاء معطِّل يوقف كل الـ tasks لأنها تشترك في thread واحد. ‏`unsafe`
تحدد أين تبحث، وليست sandbox.

## 6. التوافق

كل إضافة اسم جديد تحت `Nawa.FFI` أو method غير موجود اليوم. تعريفات `external` الحالية تبقى بمعناها. إصلاح
العيبين 1 و 3 يغير سلوكًا خاطئًا اليوم: قيمة معامل يراها C، وخطأ وقت تشغيل بدل `Char` غير صالح. ويبقى NIR
النسخة 5: العمليات الجديدة استدعاءات natives بالاسم.
