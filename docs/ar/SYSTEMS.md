# ‏NAWA Systems

[English](../en/SYSTEMS.md) | [العربية](SYSTEMS.md)

ميزات الأنظمة: أنواع بأحجام محددة، وذاكرة يدوية، واستدعاء C. **للبرامج المبنية فقط** (`nawa build` أو `nawac`)، على x86-64 ‏Windows و Linux. الـ VM والـ REPL يرفضانها برسالة. تنفيذها في واجهة Nawa وحدها.

مثال كامل: `examples/systems/reading.nw`.

الأحجام والمحاذاة في `selfhost/Target.nw`. الـ target الوحيد المدعوم والمختبر x86-64.

## 1. الأنواع الـ native

```
import Nawa.Types.*;

native record Header(kind as Byte, size as UnsignedInteger32);
```

`native record` هو `record` عادي (حقوله تُعطى مرة، ويقارن ويطبع بقيمته) لكن حقوله لها حجم، وتخطيطه تخطيط C.

| النوع | الحجم = المحاذاة |
| --- | --- |
| `Bool` و `Byte` و `Int8` و `AnsiCharacter` | 1 |
| `Short` و `Word` و `WideCharacter` | 2 |
| `Int32` و `UnsignedInteger32` و `Float32` و `Char` | 4 |
| `Int` و `UnsignedInteger64` و `Float` | 8 |

- كل حقل على محاذاته، وحجم الـ record مضاعف لأكبر محاذاة فيه.
- ممنوع: `String` و `Array` والـ classes، و record بلا حقول أو بـ `of` أو يحوي نفسه.
- `?` مسموح للمؤشرات وحدها (`Pointer?` و `RawPointer?`، وتُخزن 0 لـ null)، لا للأعداد ولا للـ records.
- `Int8` جديد: من -128 إلى 127، ويعمل كنوع عددي عادي في الـ VM أيضًا.

```
Memory.sizeOf of Header()           // 8
Memory.alignOf of Header()          // 4
Memory.offsetOf of Header("size")   // 4
```

هي أرقام تُحسب وقت البناء. لا تقبل نوعًا عامًا `T`.

الاختبار: `tests/native.rs` يقارن التخطيط ببرنامج C (`tests/native/layout.c`) على النظامين.

## 2. المؤشرات و Slice

| يُكتب | معناه |
| --- | --- |
| `Pointer of T` | عنوان قيمة من النوع `T`. لا يكون null |
| `Pointer? of T` | المؤشر نفسه قد يكون null |
| `RawPointer` و `RawPointer?` | عنوان بلا نوع |
| `Slice of T` | عنوان أول عنصر وعدد العناصر |
| `Slice? of T` | الـ Slice نفسها قد تكون null |

`T` نوع native: عدد أو `Bool` أو `Char` أو `native record` أو مؤشر. كل التركيبات مسموحة (`Pointer of Pointer? of Int32`، ‏`Slice? of Pointer of Int32` ...). `Pointer of Int32?` خطأ، لأن القيمة في الذاكرة الـ native لا تكون null.

القابل لـ null لا يُستعمل قبل الفحص، مثل أي نوع `?` في اللغة:

```
function first(values as Slice? of Int32) as Int
    if values == null then
        return -1;                // Slice غير موجودة
    end
    if values.length == 0 then
        return 0;                 // موجودة وفارغة: ليست null
    end
    unsafe
        return values[0];
    end
end
```

التضييق يحدث بالفحص فقط: `var p as Pointer? of Int32 = null; p = q;` ما زال يحتاج `if p != null`.

| العملية | تحتاج `unsafe` |
| --- | --- |
| `p.read()` و `p.write(v)` | نعم |
| `p.offset(n)` (بعدد العناصر) و `p.raw()` | لا |
| `s[i]` قراءة وكتابة، و `s.fill(v)` و `s.copyFrom(t)` | نعم |
| `s.length` و `s[a..<b]` و `s.at(i)` و `s.pointer()` | لا |
| `r.offset(bytes)` | لا |
| `Memory.allocate` و `free` و `cast` ونداء `external` | نعم |

- كل وصول عبر Slice مفحوص الحدود. الوصول عبر مؤشر غير مفحوص.
- `==` بين مؤشرين يقارن العنوان، وبين Slice وأخرى العنوان والطول.
- المؤشر 8 bytes والـ Slice ‏16 byte، قيم لا objects: `at` و `offset` و `pointer` و slicing لا تحجز. الحجز فقط عند وضعها حيث يلزم object (`Array` و `Map` و `Tuple` و `Any` وحقل): [التمثيل الـ native](NATIVE-REPRESENTATION.md).
- لا تُكتب بـ `new`.

### التمثيل في الذاكرة

- المؤشر داخل `native record` أو Slice: ‏8 bytes فيها العنوان، و 0 معناه null. قراءة 0 حيث يُنتظر `Pointer of T` خطأ.
- الـ Slice **لا تُخزَّن** في ذاكرة native ولا تعبر إلى C. مرّر `s.pointer()` و `s.length`. (تمثيلها داخل Nawa: العنوان والطول، و null = كلاهما 0. ليست C ABI.)

## 3. الذاكرة اليدوية و `unsafe`

```
unsafe
    var block = Memory.allocate of Int32(10);   // Slice of Int32
    defer Memory.free(block);
    block[0] = 100;
    var p = block.pointer();
    var value = p.read();
end
```

| العملية | ما تفعله |
| --- | --- |
| `Memory.allocate of T(n)` | يحجز n عنصرًا مملوءة بأصفار. لا يرجع null أبدًا: الفشل خطأ وقت التشغيل |
| `Memory.allocate of T(n, value)` | يملؤها بـ `value`. **إلزامي** لو `T` فيه مؤشر لا يقبل null، لأن الصفر ليس قيمة صحيحة له |
| `Memory.free(x)` | يحرر ما رجع من `allocate` (Slice أو مؤشر بدايته) |
| `Memory.copy(to, from)` | ينسخ عناصر `from` كلها إلى أول `to`. التداخل مسموح |
| `Memory.fill(x, v)` | يملأ الـ Slice |
| `Memory.addressOf(s[i])` | مؤشر العنصر. **لعناصر Slice فقط**، لا للمتغيرات المحلية |
| `Memory.cast of T(raw)` | `RawPointer` إلى `Pointer of T`، مع فحص المحاذاة |

- `n` سالبة، أو `n * حجم T` أكبر من المتاح: خطأ. `n = 0`: ‏Slice طولها 0 بعنوان غير null، وتُحرَّر مثل غيرها.
- `Memory.limit` يشمل الذاكرة اليدوية.
- **الملكية:** من حجز يحرر. تمرير مؤشر أو Slice لا ينقل الملكية، والمترجم لا يتتبعها.
- **العمر:** فحص الحدود **ليس** ضمانًا للعمر. Slice لذاكرة محررة تظل حدودها صحيحة وبياناتها لا.
- الـ GC لا يدخل الكتل اليدوية، ولا توضع فيها مراجع GC (الأنواع تمنع ذلك). المؤشر لا يُبقي كتلته حية.

`unsafe ... end` أو `unsafe function`. الـ `unsafe function` لا تُنادى إلا داخل `unsafe` ولا تُمرَّر كقيمة. دالة عادية يمكنها أن تحتوي `unsafe`، وصحتها مسؤولية كاتبها.

### سلوك غير معرف (UB)

بدون `--check-memory`:

- قراءة أو كتابة بعد `free`.
- مؤشر خرج عن كتلته (`offset`، أو `Memory.cast` لنوع أكبر).
- عنوان غير صحيح رجع من C.
- كتابة متزامنة من C على نفس الذاكرة.

المحدد دائمًا: تجاوز حدود Slice، و null، وتحرير ما ليس بداية كتلة حية: كلها أخطاء برسالة. لكن المؤشر لا يحمل هوية حجزه: لو أُعيد استعمال العنوان فتحرير المؤشر القديم يحرر الكتلة الجديدة دون رسالة. التفاصيل: [نموذج الذاكرة](MEMORY-MODEL.md).

## 4. فحص أخطاء الذاكرة

```
nawa build app.nw --check-memory
```

(أو المتغير `NAWA_CHECK_MEMORY=1` وقت البناء، وبه يعمل `nawac` أيضًا.)

- كل قراءة وكتابة ونسخ يُبحث عن عنوانها: `use after free` مع مكان التحرير، أو `not inside allocated memory`.
- `double free` مع مكان التحرير الأول، ما دامت الكتلة ما زالت محجوزة للفحص (آخر 16MB محررة).
- عند انتهاء البرنامج بنجاح: قائمة الـ leaks (الحجم والعدد ومكان الحجز) على stderr. رمز الخروج لا يتغير، ولا تظهر مع `Env.exit`.
- الكتل المحررة تُحجز حتى يتحرر 16MB بعدها، فاستعمال أقدم من ذلك قد يفلت.
- أبطأ بكثير. بدونه لا توجد أي تكلفة.

## 5. ‏FFI: استدعاء C

```
external function abs(v as Int32) as Int32;
external function sum(values as Pointer of Int32, count as Int) as Int;
```

```
nawa build app.nw --link sum.o        # ملف object أو مكتبة
nawa build app.nw --link m            # مكتبة بالاسم: -lm
```

- اسم الدالة هو رمز C نفسه. النداء داخل `unsafe` دائمًا.

| Nawa | C |
| --- | --- |
| `Int8` / `Byte` | `int8_t` / `uint8_t` |
| `Short` / `Word` | `int16_t` / `uint16_t` |
| `Int32` / `UnsignedInteger32` | `int32_t` / `uint32_t` |
| `Int` / `UnsignedInteger64` | `int64_t` / `uint64_t` |
| `Bool` | `bool` |
| `Float32` / `Float` | `float` / `double` |
| `AnsiCharacter` / `WideCharacter` / `Char` | `char` / `char16_t` / `char32_t` |
| `Pointer` / `RawPointer` (و `?`) | مؤشر (و `?` = قد يكون `NULL`) |

- `int` و `long` في C تُكتب بحجمها: `int` = ‏`Int32`، و `long` ‏8 bytes على Linux و 4 على Windows.
- مؤشر راجع لا يقبل null ورجع `NULL`: خطأ.
- `native record` يُمرَّر **بمؤشر** فقط.
- غير مدعوم: `String` و Slice مباشرة، و struct بالقيمة، و callbacks، و varargs، وتحميل وقت التشغيل، و export من Nawa إلى C.
- C له buffer خاص للطباعة: قد يختلف ترتيب `printf` و `echo!`.
- `nawac` يقبل `--link` أيضًا. فحص الذاكرة معه بالمتغير `NAWA_CHECK_MEMORY=1`.

## 6. النصوص في الاتجاهين

`import Nawa.FFI;` يعطي تحويلات صريحة. لا شيء يتحول أو يحجز من نفسه. القائمة الكاملة في
[المكتبة القياسية](STDLIB.md#nawaffi).

```
var name = FFI.cString("Nawa");           // UTF-8 ثم 0؛ محجوز: حرره
defer Memory.free(name);
var back = FFI.textFromCString(name.pointer(), name.length);
```

- التحويل المرفوض (UTF-8 أو UTF-16 غير صالح، أو U+0000 داخل C string، أو لا terminator داخل الحد) يرمي
  `FfiError`. أما العنوان الخاطئ فلا يُلتقط: يوقف البرنامج. وذاكرة owned buffer عنوان خاطئ: C تأخذها لنداء
  واحد فقط.
- ‏UTF-16 يُحمل في وحدات `Word`. الـ `WideCharacter` حرف واحد، فلا يحمل surrogate منفردًا.

## 7. ذاكرة يملكها C

`FFI.slice of T(pointer, length)` تعطي `ForeignSlice of T`:

```
external function c_numbers(count as Pointer of Int) as Pointer of Int32;
external function c_free(data as Pointer of Int32);

unsafe function show()
    var count = Memory.allocate of Int(1);
    defer Memory.free(count);
    var data = c_numbers(count.pointer());
    defer c_free(data);                              // C gave it: C frees it
    var numbers = FFI.slice of Int32(data, count[0]); // a ForeignSlice of Int32
    for i in 0..<numbers.length do
        echo! numbers[i];
    end
end
```

| العملية | ما تفعله |
| --- | --- |
| `f[i]` و `f[i] = v` | مفحوصة الحدود؛ تحتاج `unsafe` |
| `f[a..<b]` و `f.slice(a, b)` | جزء منها، ويظل أجنبيًا |
| `f.length` و `f.at(i)` و `f.pointer()` | الطول؛ و `Pointer of T` |
| `f.fill(v)` | تملؤها؛ `unsafe` |
| `f.copyTo(s)` و `f.copyFrom(s)` | من وإلى `Slice of T` تخص NAWA؛ `unsafe` |

- الـ foreign slice لا تملك أبدًا: لا release لها، و `Memory.free(f)` لا تُترجم.
- يُرفض إنشاؤها مع: طول سالب، أو حجم يفيض، أو محاذاة خاطئة، أو مدى يمس ذاكرة `Memory.allocate` أو
  `OwnedBuffer`، أو مدى فارغ يبدأ داخلها.
- `f.pointer()` و `f.at(i)` يرفضان عنوانًا أخذته NAWA بعد ذلك. المضمون وغير المضمون في
  [نموذج الذاكرة](MEMORY-MODEL.md#ذاكرة-يملكها-c).
- ‏UTF-8 بطول صريح: `FFI.textFromForeignUtf8(f)` على `ForeignSlice of Byte` تنسخها كلها، ومعها U+0000، إلى
  `String`، ولا تحرر شيئًا.
- **الطول والعمر على مسؤوليتك.** ‏NAWA لا تعرف حجم ذاكرة C ولا متى يحررها. طول خاطئ أو استعمال بعد تحرير C
  لها سلوك غير معرف.
- ‏`NULL` غير مقبول: المعامل `Pointer of T`، فافحص `Pointer? of T` أولًا.

## 8. إعارة OwnedBuffer لـ C

```
external function fill(data as Pointer of Byte, count as Int);

function main()
    var buffer = owned Buffer of Byte(16);
    borrow mut buffer as view
        unsafe
            fill(view.pointer(), view.length);
        end
    end
end
```

`view.pointer()` تُكتب فقط كـ argument مباشر لدالة `external`، على `MutableView`، داخل `unsafe`. لا تُخزَّن ولا
تُرجَع ولا تُلتقط ولا تُعطى لدالة NAWA أو task، ولا لدالة ترجع مؤشرًا. الاستعارة تستمر حتى يرجع النداء. يمكن كتابة
نفس الـ view مرتين في نداء واحد: العنوانان متداخلان، فيجب أن تسمح دالة C بذلك صراحة (`restrict` يمنعه). أما
استعارتان mutable لنفس الـ buffer فما زالتا مرفوضتين. وما لا
تستطيع NAWA فحصه هو ما **تتعهد** به أنت عن دالة C: لا تحتفظ بالعنوان، ولا تحرره، ولا تتجاوز الطول، ولا
تستعمله لاحقًا أو من thread آخر.

## 9. الحدود

- ‏x86-64 على Linux و Windows، وللبرامج المبنية فقط.
- ليس بعد: struct بالقيمة، و callbacks، و varargs، و export من NAWA إلى C، وتحميل وقت التشغيل.
- ‏`--check-memory` يفحص ذاكرة NAWA ولا يجعل C آمنًا: المدى الأجنبي يُفحص فقط مقابل ما تعرفه NAWA، و
  `p.read()` عبر مؤشر داخل ذاكرة C مرفوضة؛ استعمل `FFI.slice`.
