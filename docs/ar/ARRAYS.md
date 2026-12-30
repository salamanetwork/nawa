# نظام المصفوفات (مواصفة المرحلة 2)

[English](../en/ARRAYS.md) | [العربية](ARRAYS.md)

**الحالة:** ‏2.1 (`Array with depth`) و 2.2 (المستطيلة) و 2.3 (تخزين مضغوط للأنواع الأساسية) منفذة، في الواجهة المكتوبة بـ NAWA فقط (VM و `nawa build`). الباقي في قائمة التنفيذ تحت.

## الموجود قبل المرحلة

`Array of T` ديناميكية ومتداخلة وjagged، و literals، و `add` و `removeAt` و `contains` و `sort` و `joinText`، و slicing بنسخ، و `map` و `filter` وغيرها في `Core`. كل عنصر يأخذ اليوم 16 byte (القيمة وعلامة وجودها)، بلا تخزين compact.

## المتداخلة بعمق

`Array with depth N of T` هي **نفس نوع** `Array of Array of ... T`. ‏N رقم مكتوب من 1 إلى 64 (الثوابت المسماة غير مدعومة). `with` و `depth` و `rank` ليست كلمات محجوزة. لا تُنشأ المصفوفات الداخلية تلقائيًا.

## المستطيلة

```nawa fragment
var vector as Array of Int[100];                 // 100 صفر
var matrix as Array of Int[10, 20];              // [rows, columns]
var cube as Array of Double[10, 20, 30];
var d as Array of Double[rows, columns];         // الأحجام وقت التشغيل
var names as Array of String[2, 2] = "x";        // قيمة يبدأ بها كل عنصر
matrix[2, 5] = 100;
matrix[2, 5] += 1;

function trace(m as Array with rank 2 of Double) as Double   // كتابة النوع بلا أحجام
var cube40 as Array with rank 40 of Int;                     // نوع فقط: لا تنشئ شيئًا
```

- **النوع:** الـ rank (من 1 إلى 64) ونوع العنصر جزء من النوع، والأحجام ليست منه. `Array of Int[100]` هي `Array with rank 1 of Int`، وليست `Array of Int`: حجمها ثابت ولا يوجد لها `add`.
- **الصنع:** بكتابة الأحجام فقط. الـ constructor الداخلي لا يُنادى من البرنامج.
- **التخزين:** متجاور row-major: آخر index هو الأسرع تغيرًا.
- **الأعضاء:** `rank`، `length`، `isEmpty`، `shape()`، `strides()`، `fill(value)`، `copy()`، `toArray()`، `get(...)`، `set(..., value)`. وللـ rank 2 فقط: `row(i)` و `column(j)` و `transpose()`، وكلها **نسخ** لا views.
- **نوع بلا أحجام** لا يحجز ذاكرة، والمتغير يحتاج قيمة قبل استعماله (الـ checker يرفض غير ذلك).
- `Array of Double[,]` غير منفذة: `with rank` هي الصيغة.

## القواعد والدلالات

| الموضوع | القاعدة |
| --- | --- |
| Assignment و Reference | المتغير يشير إلى المصفوفة. `var b = a;` لا ينسخ، والتعديل من `b` يظهر في `a` |
| Parameters و Return | تمرير المرجع نفسه، بلا نسخ |
| Copy | `copy()` مصفوفة جديدة بنفس الشكل. العناصر التي هي objects تظل مشتركة (shallow) |
| Clone (deep) و Move | غير موجودين. لا يوجد أي نسخ عميق ضمني. الـ move ينتظر [OWNERSHIP.md](OWNERSHIP.md) |
| Equality | `==` مرفوضة كما في `Array` |
| Literals | ‏`var m as Array of Int[2, 2] = [[1, 2], [3, 4]];` عند التعريف فقط، بأحجام مكتوبة أرقامًا، وكل بُعد يُطابَق وقت الترجمة |
| Initialization | صفر النوع: `0` و `0.0` و `false` و `""` و `'\0'` و `null` للأنواع `T?`. غير ذلك يحتاج `= value` بعد الأحجام |
| `= value` لنوع object | **نفس** الـ object في كل العناصر |
| Generics | تعمل داخل class و function عامة، وبكتابة الأنواع صراحة: `total of Int(m)` |
| أحجام صفرية | صالحة: `length` صفر و `isEmpty` صحيحة، وأي index خطأ |
| Shape compatibility | التوافق بالنوع فقط (rank و element). اختلاف الأحجام يُفحص وقت التشغيل في العمليات التي ستحتاجه |
| فشل الإنشاء | حجم سالب، أو overflow في حاصل الضرب، أو تجاوز حد الذاكرة: خطأ قاتل بالسطر، لا يُلتقط بـ `catch`، ولا تنتج مصفوفة ناقصة |
| الحدود | كل index يُفحص على بُعده، والرسالة تذكر رقم البُعد (من 0) وحجمه |
| التغيير من خارج المالك | مصفوفة في field لـ object آخر لا تُكتب بـ `other.m[i, j] = v`، كما في `Array` |

**غير مدعوم بعد:** كتابة الأحجام على field في class (يُكتب النوع `with rank` ويُعطى القيمة في الـ constructor)، و `for x in` على المستطيلة، و `^` مع أكثر من index.

## كيف نُفذت

`selfhost/Grids.nw` يكتب بـ NAWA class عامة لكل rank مستعمل، ونظام الـ generics ينسخها لكل نوع عنصر. لذلك لا يعرف الـ backend عنها شيئًا غير native واحد لرسالة خطأ الحدود. الأحجام محفوظة أيضًا في fields، ففحص الـ index مقارنتان داخل الكود، ولا يُنادى الـ runtime إلا عند الخطأ.

## التخزين المضغوط

`runtime/storage.rs` يحدد تخطيط عناصر **كل** مصفوفة (الديناميكية والمستطيلة):

| النوع | bytes للعنصر | التوسيع إلى 8 bytes |
| --- | --- | --- |
| `Bool`، `Byte`، `Bit`، `AnsiCharacter` | 1 | أصفار |
| `Int8` | 1 | إشارة |
| `Short` | 2 | إشارة |
| `Word`، `WideCharacter` | 2 | أصفار |
| `Int32` | 4 | إشارة |
| `UnsignedInteger32`، `Char` | 4 | أصفار |
| `Float32` | 4 | `f32` إلى `f64` |
| `Int`، `UnsignedInteger64`، `Float` | 8 | |
| `T?`، والنصوص والـ objects، و `List` و `Map` و tuple | 16 | |

**واصف التخزين** (في الـ runtime): العرض، وطريقة التوسيع (ومنها الإشارة). المحاذاة = العرض. تصنيف الـ GC: الجامع يقرأ الـ 16 byte فقط.

**كيف يصل العرض:** ‏`Byte` يصبح `i64` في NIR. الـ type checker يسجل النوع المحدد لكل `[...]`، فيُنتج الـ lowering تعليمة `newpacked` ([Module نسخة 5](NIR-MODULE.md)). القراءة والكتابة والنمو لا تحتاج معلومة: المصفوفة نفسها تعرف تخطيطها.

**لا قطع للقيم:** قيمة لا تعود كما هي من الصيغة الضيقة (أو `null`) تحول المصفوفة كلها إلى 16 byte أولًا. المترجم لا يسمح بذلك (`Array of Byte` ليست `Array of Int`)، وإن حدث فالخسارة ذاكرة فقط. لذلك لا يمكن لعدم تطابق الواصف أن يغير قيمة.

- الـ VM لا يضغط، ونتيجته نفسها (`tests/newfront/packed.nw` و `widths.nw`).
- المضغوط **لا** يعني أن عنوانه يصلح للـ C: ‏`add` قد تنقله.
- **`native record` داخل مصفوفة** لم يبدأ.
- `Float32(1)` من `Int` لا يُبنى بعد (`not yet: llvm: i64 into Float32`)، وهو قصور سابق لهذه المرحلة.

## Typed load/store (تصميم، لم يُنفذ)

اليوم كل `data[i]` نداء runtime يقرأ الواصف. المقترح، إذا أثبت القياس الحاجة:

1. ‏NIR: ‏`load.elem <layout>` و `store.elem <layout>` بعد فحص صريح للـ index. الـ layout نفسه المستعمل في `newpacked`.
2. شرط: عنوان البيانات ثابت خلال الوصول. ‏`add` تنقله، فيُعاد قراءته بعد أي نداء.
3. شرط: تخطيط المصفوفة معروف وقت الترجمة، فيُلغى التوسيع التلقائي لهذه الأنواع أو يبقى فحصه.
4. الـ backend يولد `getelementptr` و `load` و `sext`/`zext`/`fpext`. لا يعتمد على AST.

## القياس (29 ديسمبر 2026)

`python3 bench/newfront/arrays/run.py <nawa>` يطبع إصدار nawa و clang والجهاز. البناء بـ `nawa build` كما هو، وتشغيلة تسخين لا تُحسب، ثم 5: الوسيط [الأقل – الأعلى]. Linux x86-64، ‏2 CPUs، ‏clang 18.1.3 (الأوقات متذبذبة).

| البرنامج | الوقت | الذاكرة |
| --- | --- | --- |
| ‏16 مليون `Byte` | 0.49 s [0.45–0.50] | 18 MB (كانت 157، وقبل الضغط 279) |
| ‏4 مليون `Short` | 0.16 s [0.15–0.17] | 16 MB |
| ‏4 مليون `Int32` | 0.10 s [0.09–0.14] | 18 MB |
| ‏4 مليون `Int` (ديناميكية) | 0.13 s [0.12–0.14] | 33 MB (كانت 96) |
| ‏4 مليون `Int?` | 0.16 s [0.15–0.18] | 96 MB |
| مليون `String` (نفس النص) | 0.04 s [0.04–0.05] | 26 MB |
| مصفوفة مصفوفات 2000×2000 | 0.23 s [0.20–0.23] | 35 MB |
| مستطيلة 2000×2000 | 0.35 s [0.30–0.48] | 33 MB |

المستطيلة ما زالت أبطأ من مصفوفة المصفوفات: هذا ما يبرر Typed load/store وإلغاء الـ virtual call، ولم يُقس نصيب كل منهما بعد.

## Element factory: ‏`each`

```text
var numbers as Array of Int[100] = each function(index) => index * 2;
var points as Array of Point[2, 2] = each function(row, column) => new Point(row + column);
```

- ‏`each` كلمة سياقية: لها معناها فقط بعد `=` في تعريف بأحجام، وقبل `function` أو اسم. تظل اسمًا عاديًا في غير ذلك.
- عدد المعاملات = الـ rank، بترتيب الأبعاد. تعبير الدالة يُحسب مرة واحدة، ثم تُنادى لكل عنصر بترتيب row-major. حجم صفري: لا نداء.
- `= value` بلا `each`: قيمة واحدة مشتركة، تُحسب مرة.
- الفشل أثناء التهيئة: المصفوفة لا تظهر للبرنامج لأن الـ constructor لم يرجع، والجامع يحرر ما صُنع. خطأ الـ runtime القاتل ينهي البرنامج.

## القراءة بالترتيب والطباعة

- ‏`for x in m`: كل العناصر row-major، على **نسخة** من العناصر كما في المصفوفة العادية.
- ‏`m.nested()`: مصفوفات داخل مصفوفات بنفس القيم.
- ‏`echo!(m)` و `"${m}"` يطبعان نفس شكل `nested()`، ومعه في `echo!("m =", m)`. مصفوفة **من** مصفوفات مستطيلة، و `Grid?`، لا تُطبع مباشرة.

## Metadata و reshape

```text
var m as Array of Int32[2, 3] = [[1, 2, 3], [4, 5, 6]];
m.elementSize;      // 4
m.dataByteSize;     // 24
var r = m.reshape(3, 2);   // [[1, 2], [3, 4], [5, 6]]
```

ثلاثة أشياء مختلفة، والـ API يعطي الأول فقط:

| المقياس | المعنى | متاح |
| --- | --- | --- |
| الحجم المنطقي | ‏`elementSize` و `dataByteSize = length * elementSize` | نعم، ونفس القيمة على الـ VM والـ native |
| التخزين الفعلي | ما تأخذه العناصر في الذاكرة (الـ VM لا يضغط، والـ native يضغط الأنواع العددية) | لا |
| overhead الـ GC والـ runtime | headers والـ object الغلاف | لا |

‏`elementSize`: ‏`Bool` و `Byte` و `Int8` و `AnsiCharacter` = 1، و `Short` و `Word` و `WideCharacter` = 2، و `Int32` و `UnsignedInteger32` و `Float32` و `Char` = 4، و `Int` و `Float` و `UnsignedInteger64` = 8. باقي الأنواع (`String` و objects و `T?` وغيرها) ليس لها الخاصيتان: خطأ ترجمة. المصفوفات الديناميكية ليس لها الخاصيتان بعد.

‏`reshape(d0, d1, ...)`:

- حجمان أو أكثر؛ للبُعد الواحد `toArray()`. الـ rank الناتج هو عدد الأحجام المكتوبة، فهو معروف في النوع.
- نسخة **مستقلة** بنفس ترتيب row-major (العناصر التي هي objects مشتركة). الـ zero-copy ينتظر الـ views.
- حجم سالب، أو overflow في حاصل الضرب، أو عدد عناصر مختلف: خطأ قاتل بالسطر.

## استكمال لاحق (طلب المالك، لا يعطل الملكية)

1. ‏`elementSize` و `dataByteSize` للديناميكية حين يكون تمثيل العنصر واضحًا.
2. ‏native record بعد تثبيت Target Data Layout.
3. طباعة المستطيلة nullable.
4. طباعة مصفوفة تحوي مستطيلات.
5. ‏rectangular literal خارج تعريف المتغير.
6. التهيئة بأبعاد وقت التشغيل مع فحص الشكل.
7. ‏`reshape(n)` إلى rank 1 (ليست `toArray()`: الأولى مستطيلة والثانية ديناميكية).

`reshape` و `row` و `column` و `transpose` تظل نسخًا. الـ views بلا نسخ مع الاستعارة.

## قائمة التنفيذ

| البند | أين | الحالة |
| --- | --- | --- |
| Dynamic، Nested، Jagged | Compiler Core | موجود |
| `with depth` | Compiler Core | تم |
| Fixed-size، Multidimensional، Runtime dimensions | Compiler Core | تم |
| Rank، Shape، Strides، Multi-index، Bounds checking، Initialization | Compiler Core | تم |
| Copy | Compiler Core | تم للمستطيلة |
| Compact storage: كل الأنواع العددية و `Char` و `Bool` | Compiler Core | تم (الـ native) |
| Compact storage: ‏native record | Compiler Core | لم يبدأ |
| Typed load/store/index في NIR | Compiler Core | تصميم فقط |
| Element factory ‏`each` | Compiler Core | تم |
| Printing | Library + Core | ‏`nested()` و `echo!(m)` تم |
| Array literals للمستطيلة | Core | تم عند التعريف |
| Native arrays و Owned arrays | Compiler Core | بعد الملكية |
| Borrowed views و Slicing و Row/Column views و Strided views | Compiler Core | بعد الملكية |
| Iteration (`for x in`) | Core | تم |
| `elementSize` و `dataByteSize` | Core | تم للمستطيلة |
| API شامل | Standard Library | 2.4 |
| Search، Sorting، Functional ops، Aggregation | Standard Library | الموجود في `Core` للديناميكية، والباقي 2.4 |
| Reshape، Flatten، Transpose، Axis manipulation | Standard Library | `toArray()` (هي flatten)، و `reshape`، و `transpose()` للـ rank 2. الباقي لم يبدأ |
| Broadcasting، Vector/Matrix/Tensor ops، Statistics | `Nawa.Numerics` | لاحقًا |
| Sparse | `Nawa.Numerics` | لاحقًا |
| FFI للمصفوفات | Compiler Core | مع مرحلة FFI |
| SIMD و Optimization | Compiler Core (backend) | لاحقًا |
