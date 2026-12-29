# نظام المصفوفات (مواصفة المرحلة 2)

**الحالة:** ‏2.1 (`Array with depth`) و 2.2 (المستطيلة) و 2.3 (تخزين مضغوط للأنواع الأساسية) منفذة، في الواجهة المكتوبة بـ NAWA فقط (VM و `nawa build`). الباقي في قائمة التنفيذ تحت.

## الموجود قبل المرحلة

`Array of T` ديناميكية ومتداخلة وjagged، و literals، و `add` و `removeAt` و `contains` و `sort` و `joinText`، و slicing بنسخ، و `map` و `filter` وغيرها في `Core`. كل عنصر يأخذ اليوم 16 byte (القيمة وعلامة وجودها)، بلا تخزين compact.

## المتداخلة بعمق

`Array with depth N of T` هي **نفس نوع** `Array of Array of ... T`. ‏N رقم مكتوب من 1 إلى 64 (الثوابت المسماة غير مدعومة). `with` و `depth` و `rank` ليست كلمات محجوزة. لا تُنشأ المصفوفات الداخلية تلقائيًا.

## المستطيلة

```nawa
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
- **الأعضاء:** `rank`، `length`، `isEmpty`، `shape()`، `strides()`، `fill(value)`، `copy()`، `toArray()`، `get(...)`، `set(..., value)`.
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
| Literals | لا يوجد literal للمستطيلة بعد |
| Initialization | صفر النوع: `0` و `0.0` و `false` و `""` و `'\0'` و `null` للأنواع `T?`. غير ذلك يحتاج `= value` بعد الأحجام |
| `= value` لنوع object | **نفس** الـ object في كل العناصر |
| Generics | تعمل داخل class و function عامة، وبكتابة الأنواع صراحة: `total of Int(m)` |
| أحجام صفرية | صالحة: `length` صفر و `isEmpty` صحيحة، وأي index خطأ |
| Shape compatibility | التوافق بالنوع فقط (rank و element). اختلاف الأحجام يُفحص وقت التشغيل في العمليات التي ستحتاجه |
| فشل الإنشاء | حجم سالب، أو overflow في حاصل الضرب، أو تجاوز حد الذاكرة: خطأ قاتل بالسطر، لا يُلتقط بـ `catch`، ولا تنتج مصفوفة ناقصة |
| الحدود | كل index يُفحص على بُعده، والرسالة تذكر رقم البُعد (من 0) وحجمه |
| التغيير من خارج المالك | مصفوفة في field لـ object آخر لا تُكتب بـ `other.m[i, j] = v`، كما في `Array` |

**غير مدعوم بعد:** كتابة الأحجام على field في class (يُكتب النوع `with rank` ويُعطى القيمة في الـ constructor)، و `for x in` على المستطيلة، وطباعتها مباشرة (استعمل `toArray()`)، و `^` مع أكثر من index.

## كيف نُفذت

`selfhost/Grids.nw` يكتب بـ NAWA class عامة لكل rank مستعمل، ونظام الـ generics ينسخها لكل نوع عنصر. لذلك لا يعرف الـ backend عنها شيئًا غير native واحد لرسالة خطأ الحدود. الأحجام محفوظة أيضًا في fields، ففحص الـ index مقارنتان داخل الكود، ولا يُنادى الـ runtime إلا عند الخطأ.

## التخزين المضغوط

`runtime/storage.rs` يحدد تخطيط عناصر **كل** مصفوفة (الديناميكية والمستطيلة):

| النوع | bytes للعنصر (كان 16) |
| --- | --- |
| `Int`، `UnsignedInteger64`، `Float`، والأنواع الأضيق حاليًا | 8 |
| `Char` | 4 |
| `Bool` | 1 |
| `T?`، والنصوص والـ objects، و `List` و `Map` و tuple | 16 |

- الجامع لا يقرأ المضغوط أبدًا، فلا يمكن أن يفسر عددًا على أنه مرجع.
- النمو والـ reference semantics والنسخ والحدود كما هي. الـ VM لا يضغط، ونتيجته نفسها (`tests/newfront/packed.nw`).
- **`Byte` و `Int8` و `Int32` و `Float32` ما زالت 8 bytes:** ‏NIR لا يحمل عرض العنصر. الخطوة التالية: إضافة element layout إلى NIR.
- المضغوط **لا** يعني أن عنوانه يصلح للـ C: ‏`add` قد تنقله.

## القياس (29 ديسمبر 2026)

`python3 bench/newfront/arrays/run.py <nawa>` على Linux x86-64، جهاز التطوير (الأوقات متذبذبة، خذها تقريبية):

| البرنامج | قبل | بعد |
| --- | --- | --- |
| ديناميكية 4 مليون `Int` | 0.21 s، ‏96 MB | 0.12–0.15 s، ‏33 MB |
| مصفوفة مصفوفات 2000×2000 | 0.33 s، ‏66 MB | 0.24–0.27 s، ‏35 MB |
| مستطيلة 2000×2000 | 0.53 s، ‏96 MB | 0.39 s، ‏33 MB |
| ‏16 مليون `Byte` | 0.73 s، ‏279 MB | 0.62–0.70 s، ‏157 MB |

المستطيلة ما زالت أبطأ من مصفوفة المصفوفات. القراءة والكتابة ما زالتا نداء runtime لكل عنصر: ‏Typed NIR operations للـ load/store هي التحسين التالي.

## Element factory (معتمدة كقدرة، وتحتاج RFC للصيغة)

`var points as Array of Point[2, 2] = function(row, column) => new Point(row + column);`

مقترح: ترتيب row-major، والفشل يوقف التهيئة ولا تنتج مصفوفة. **مشكلة يجب حلها في الـ RFC:** إذا كان نوع العنصر نفسه دالة، تصير `= f` غامضة بين القيمة والـ factory. مقترح: كلمة صريحة، مثل `= each function(...)`.

## قائمة التنفيذ

| البند | أين | الحالة |
| --- | --- | --- |
| Dynamic، Nested، Jagged | Compiler Core | موجود |
| `with depth` | Compiler Core | تم |
| Fixed-size، Multidimensional، Runtime dimensions | Compiler Core | تم |
| Rank، Shape، Strides، Multi-index، Bounds checking، Initialization | Compiler Core | تم |
| Copy | Compiler Core | تم للمستطيلة |
| Compact storage: ‏Int و Float و Char و Bool | Compiler Core | تم (الـ native) |
| Compact storage: ‏Byte و Int8 و Int32 و Float32 | Compiler Core | يحتاج element layout في NIR |
| Compact storage: ‏native record | Compiler Core | لم يبدأ |
| Typed load/store/index في NIR | Compiler Core | لم يبدأ |
| Element factory | Compiler Core | RFC |
| Printing و Array literals للمستطيلة | Library / Core | لم يبدأ |
| Native arrays و Owned arrays | Compiler Core | بعد الملكية |
| Borrowed views و Slicing و Row/Column views و Strided views | Compiler Core | بعد الملكية |
| Iteration، Metadata، API شامل | Standard Library | 2.4 |
| Search، Sorting، Functional ops، Aggregation | Standard Library | الموجود في `Core` للديناميكية، والباقي 2.4 |
| Reshape، Flatten، Transpose، Axis manipulation | Standard Library | `toArray()` فقط اليوم. الباقي 2.4 |
| Broadcasting، Vector/Matrix/Tensor ops، Statistics | `Nawa.Numerics` | لاحقًا |
| Sparse | `Nawa.Numerics` | لاحقًا |
| FFI للمصفوفات | Compiler Core | مع مرحلة FFI |
| SIMD و Optimization | Compiler Core (backend) | لاحقًا |
