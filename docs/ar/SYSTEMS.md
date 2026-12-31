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

## 6. عيوب معروفة

كشفها فحص الـ FFI ولم تُصلح بعد ([التفاصيل](FFI-RFC.md)):

- ‏`--check-memory` يرفض قراءة ذاكرة يملكها C.
- معامل `AnsiCharacter` لا يُمد بالإشارة: يرى C ‏233 بدل -23 للبايت 0xE9.
- ‏`Char` القادم من C أو من ذاكرة native لا يُفحص.
