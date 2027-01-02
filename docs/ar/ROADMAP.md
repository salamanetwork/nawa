# خارطة طريق NAWA المعتمدة

[English](../en/ROADMAP.md) | [العربية](ROADMAP.md)

المصدر: قرار مالك اللغة (Ahmed Salama) بتاريخ 29 ديسمبر 2026.
المبدأ: **Simple by Design. Safe by Default. Powerful by Choice. Built to Evolve.**

هذا الملف مرجع مستقل عن أي جلسة AI: ما تقرر، وما تحقق، وما بقي.

## قرارات ثابتة

- لغة عامة الغرض. مجالات مثل الويب و AI و MCP و Embedded تأتي كمكتبات، لا ككلمات في قلب اللغة.
- المترجم المكتوب بـ NAWA هو المرجع. مترجم Rust ‏Stage 0 وأداة مقارنة، ولا يعمل إلا بطلب صريح.
- `?` بعد `Pointer` و `Slice` و `RawPointer` يخص النوع الخارجي.
- ثلاثة نماذج للذاكرة: Managed (الافتراضي) ثم Owned/Borrowed ثم Manual/Unsafe.
- المصفوفات: `Array with depth N of T` متداخلة، و `Array of T[rows, columns]` مستطيلة (row-major). نوعان مختلفان.
- الاستقلال عن Rust و LLVM و Clang هدف رسمي تدريجي. ‏LLVM يبقى backend اختياريًا.

**يحتاج قرار المالك:** تغيير الترخيص، و breaking change، تغيير syntax متفق عليه، استبدال نموذج الذاكرة، تبعية خارجية إلزامية، تغيير ضمانات الأمان، حذف مكون بلا بديل، قرار معماري كبير غير مغطى.

**كل مجموعة عمل:** تنفيذ، اختبارات (ومنها bootstrap عند الحاجة)، CI على Windows و Linux، قياس عند التأثير على الأداء، توثيق، commit مستقل، تقرير قصير.

## المرحلة 1: أساس الأنظمة

| البند | الحالة |
| --- | --- |
| `Pointer` و `RawPointer` و `Slice` و `?`، و `unsafe`، والذاكرة اليدوية | تم |
| `native record` وتخطيط C و `--check-memory` و `external function` | تم |
| null Slice مقابل Slice فارغة | تم |
| منع الرجوع الصامت لمترجم Rust، و `--link` في `nawa build` و `nawac` | تم |
| تمثيل unboxed بلا GC (مؤشر 8 bytes، ‏Slice ‏16) و GC rooting | تم: [التفاصيل](NATIVE-REPRESENTATION.md) |
| مراجعة pointer arithmetic وحدود الأمان والفاحص | تم: [نموذج الذاكرة](MEMORY-MODEL.md) |
| رسائل رفض VM و REPL | تم: تقول `use 'nawa build'` |
| Target Data Layout | الأساس تم (`selfhost/Target.nw`): x86-64 فقط. عرض العنوان في تعليمات `Llvm.nw` ينتقل في 6.1 |
| حقول class/record تحمل المؤشر مُعلَّبًا | مرحلي: الكتابة تحجز |

## الدفعات الحالية (قرار 29 ديسمبر 2026)

| الدفعة | المحتوى | الحالة |
| --- | --- | --- |
| 1: المصفوفات | إغلاق الـ internal APIs، مراجعة GC roots، قياس، تخزين مضغوط، تحسين الوصول، metadata و API، وثائق | الخمسة الأولى تمت جزئيًا أو كليًا: انظر [ARRAYS](ARRAYS.md). ‏metadata و API الإضافية لم تبدأ |
| 2: المتغيرات | [VARIABLE-SYSTEM](VARIABLE-SYSTEM.md) | **منفذة** |
| 3: الملكية والمعاملات | [OWNERSHIP](OWNERSHIP.md)، [PARAMETER-SYSTEM](PARAMETER-SYSTEM.md) | **منفذة**: المعاملات، والملكية، والاستعارة (تنتظر مراجعتها) |
| 4: سهولة اللغة | [OPTIONAL-SEMICOLONS](OPTIONAL-SEMICOLONS.md)، [ATTRIBUTES](ATTRIBUTES.md)، [FUNCTION-EXTENSIONS](FUNCTION-EXTENSIONS.md) | التحذيرات والـ attributes و `;` الاختيارية **منفذة**، و function extensions ‏PoC |

## المرحلة 2: نظام المصفوفات — جارية (2.1 إلى 2.3)

المواصفة: [ARRAYS](ARRAYS.md). ‏2.1 (`Array with depth`) ثم 2.2 (المستطيلة) ثم 2.3 (تخزين compact) ثم 2.4 (API و views).

## المرحلة 3: Ownership و Borrowing — جارية

المواصفة: [OWNERSHIP](OWNERSHIP.md). منفذ: buffers مملوكة و `move`، ثم `View` و `MutableView` و borrow checker، ثم من المرحلة 5: تدقيق الأمان وتحليل الملكية على مسارات البرنامج وإعادة الإسناد. ثم تشخيص الملكية مع `--check-memory` والقياسات. باقٍ: المصفوفات، و non-lexical lifetimes عند الحاجة.

**المرحلة 5 من الملكية:** تم تدقيق الأمان والتحليل على المسارات وإعادة الإسناد والتشخيص والقياسات. **و5.6 (إغلاق المراجعة):** تدقيق الـ macros، واختبارات مسارات إضافية، واختبارات تشخيص من البداية للنهاية، والقياسات الناقصة، والرخصة، والوثائق. اعتُمدت. ‏[Reborrowing](REBORROWING-RFC.md) و [عقود الدوال المستعيرة](CONTRACTS-RFC.md): تصميم فقط.

**سلسلة الملكية، المرحلة 6، تكامل الذاكرة والتحقق: تمت واعتُمدت** (30 ديسمبر 2026). تختبر عمل نماذج الذاكرة الموجودة معًا
ولا تضيف ميزات. وهو اعتماد وظيفي داخل النطاق الموثق، وليس إثباتًا لأمان الذاكرة.

نقاط الحفظ (تعذر نشر الـ tags من جلسة العمل، فالـ commits مسجلة هنا):

| نقطة الحفظ | Commit |
| --- | --- |
| `phase-5-checkpoint` | `f644eefcdce81a4fc0a70718c39c1e0ab8a43ca3` |
| `ownership-memory-integration-checkpoint` | `a3c8eaaafe802c439224dc0b4aa270d3d4f0cec9` |

**مساران.** سلسلة الملكية والخطة الرئيسية كلتاهما ترقّم خطواتها، فتُسمى الخطوة بمسارها وعنوانها: "الملكية: تكامل الذاكرة" ليست
"الخطة الرئيسية: الاستقلال" التي لم تبدأ. وتبقى الأرقام القديمة كما هي.

## قابلية قراءة المصدر والتحقق من السطور المتعددة

مرحلة مستقلة ضيقة: السطور الطويلة في أي تركيب، بالصياغة الموجودة. انظر [دليل الأسلوب](NAWA-STYLE-GUIDE.md) و
[مواصفة الـ formatter](FORMATTER-SPEC.md).

## البنية التحتية للمصدر ورسائل الأخطاء الدقيقة: تمت، ومقبولة وظيفيًا

قبلتها المراجعة المستقلة في 31 ديسمبر 2026، مع إغلاق المراجعة أدناه (نقطتا `c4b41ef` و `bec0ecb`).

مدى للـ tokens والتعبيرات، ومنشأ كل تعبير، وتقارير دقيقة، و REPL يحفظ المدخل؛ دون ميزات لغة جديدة. انظر
[مواقع المصدر](SOURCE-LOCATIONS.md). غير مشمول: أعمدة في NIR، ومدى لأسماء الأنواع، وصيغة تقرير للآلة.

**إغلاق المراجعة** (تم): حدود مواضع مُتحقق منها، وحدود `SourceMap`، وطريقة لكتابة `:cancel` كنص. لاحقًا: جدول
مواضع أضغط، و RFC لمعلومات التصحيح في NIR (تبقى النسخة 5 حتى حينه).

## تعليقات التوثيق وبياناتها (NDCM): تمت

‏`///` و `/** */`، وقواعد الارتباط، والوسوم، وأمر استخراج JSON ذو إصدار
([التعليقات](DOCUMENTATION-COMMENTS.md)، [البيانات](DOCUMENTATION-METADATA.md)). على مستوى المصدر فقط: لا
reflection وقت التشغيل، ولم يتغير NIR (الإصدار 5). وهي تنتظر المراجعة المستقلة.

## NUCA (بعيدة المدى، مسجّلة فقط)

[المعمارية الموحدة للحوسبة](NUCA-ROADMAP.md): التزامن والتوازي وما بعدهما، على خطوات ببوابات مراجعة. 
## التعريفات الخاصة: تمت

‏`private` في المستوى الأعلى من الملف، وتفحصه الواجهة المكتوبة بـ NAWA ([القواعد](VISIBILITY.md)). وهي تنتظر
المراجعة المستقلة. ورؤية الحزمة مؤجلة.

## عروض القراءة فقط: تمت

‏`ReadOnlyArray` و `ReadOnlyMap` و `ReadOnlySet` في `Nawa.ReadOnly` ([العروض](READ-ONLY.md)). وهي تنتظر المراجعة
المستقلة. ولم يبدأ الثبات العميق.

## الـ callbacks: الأساس تم

فُحصت قيم الدوال والـ callbacks العامة وأُصلحت أربعة عيوب: [Callbacks](CALLBACKS.md). ونقاط التصميم
المفتوحة في [المقترح](CALLBACK-CONTRACTS-RFC.md) ولم يُعتمد.

## التعامل مع C و C++ ‏(مرتب، مسجل فقط)

1. [الـ callbacks المتزامنة مع C](FFI-CALLBACKS-RFC.md): منجز. المحتفظ بها تنتظر تصميمًا.
2. الـ callbacks المحتفَظ بها ودورة حياتها.
3. الـ records by value.
4. دوال C المتغيرة الـ arguments.
5. تحميل المكتبات المشتركة وقت التشغيل.
6. البحث عن الرموز وإعادة تسميتها.
7. أنواع C التي تختلف باختلاف المنصة.
8. C++ عبر أغلفة C ABI فقط؛ لا يُدّعى توافق مع C++ ABI.
9. أخطاء المكتبة التي يمكن التعافي منها.
10. إنهاء الـ runtime وتفريغ المكتبة فعلياً.
11. البناء الـ freestanding.

كل بند يحتاج تصميماً واعتماداً خاصين به. والـ callbacks عبر الـ threads تنتظر NUCA.

## المرحلة 4: ‏FFI و Freestanding

موجود: استيراد دوال C، وربط المكتبات وملفات object، ونصوص C في الاتجاهين، والـ foreign slices، وإعارة الـ buffers لـ C ([‏RFC](FFI-RFC.md) و [‏ABI](FFI-ABI.md) و [الخطة](FFI-PLAN.md))؛ **المرحلة 1 مقبولة ومغلقة** (نقطة `f5f0471`، وآخر كود إنتاجي `965971b`). المرحلة 2، الـ exports والمكتبات لـ C، [مُنفَّذة](EXPORTS-RFC.md) و**مقبولة قبولًا مشروطًا** (نقطة `84bc7db`، ‏NIR 5) بـ ABI تجريبي غير جاهز للإنتاج؛ وتصحيحات إقفال المراجعة (أسماء الـ header، وhost بلغة C++، والتوزيعة المعبأة) جاءت بعد هذه النقطة. باقي: callbacks، و struct بالقيمة، وتحميل وقت التشغيل، و Freestanding.

**أخطاء المكتبات القابلة للاسترداد وتفكيك الـ runtime** (مستقبلية، لم تبدأ): الاسترداد من الأخطاء المدعومة، و unwinding مع cleanup، وإرجاع الأخطاء عبر الـ C ABI، وتحرير الـ runtime، وخط واضح بين ما يُسترد وما لا يُسترد.

## المرحلة 5: المكتبة القياسية

الموجود: Core و IO و Math و File و Text و Decimal و Set و Types و Memory و Result و Process و Path و Directory و Env و Time و Random و Json و Event و Tasks. الناقص: Collections و Numerics و Net و Http و Security و Data و System. أول مشروع تطبيقي: **NAWA Network & Automation Toolkit** من NetAudit.

## المرحلة 6: الاستقلال

6.1 Backend Interface، ‏6.2 backend ‏x86-64، ‏6.3 object writers (ELF و PE/COFF)، ‏6.4 نقل الـ runtime و GC تدريجيًا، ‏6.5 linker خاص (مشروع منفصل لا يعطل ما قبله).

## المرحلة 7: المنظومة

Package manager، و LSP و formatter و linter و debugger، ثم الويب والحسابات العلمية و AI و MCP و Embedded و IoT.

## المكتبات المستهدفة

بجانب الموجود: Collections و Numerics (vectors و matrices و tensors وإحصاء، ثم sparse) و Encoding و Xml و Csv و Compression و Net (TCP و UDP و DNS) و Http و Security (بتطبيقات مدققة) و Data و System و Test و Concurrent و Logging و Diagnostics و Embedded. لا تُعاد تسمية الموجود ولا تُكرر.

## مشكلات توافق معروفة

- حرف U+000D الخام داخل نص حرفي تحذفه واجهة NAWA وتبقيه الواجهة القديمة، فيختلف النص. فرق في المعنى لا في العرض. يُقرر وحده، ولا يتغير ضمن عمل آخر.

## الوثائق

موجود: GUIDE و NIR و SEMANTICS و SYSTEMS و FOUNDATIONS، و[التمثيل الـ native](NATIVE-REPRESENTATION.md) و[نموذج الذاكرة](MEMORY-MODEL.md) و[المصفوفات](ARRAYS.md) و[الملكية](OWNERSHIP.md) و[الـ backend](BACKEND.md).

ناقص: Language Specification، و Type System، و ABI/FFI، و Runtime و GC Architecture، و Standard Library Reference، و Bootstrapping و Contribution و Testing و Developer guides، و ADRs، وسياسة التوافق. الترخيص لا يتغير إلا بقرار المالك.

## ‏NFAT (معتمد ولم يبدأ)

أنواع الـ ABI الأجنبية والتشغيل البيني، المراحل NFAT-0 إلى NFAT-5: [الوثيقة](NFAT-RFC.md). التصميم
والمراجعة الآن؛ والتنفيذ بعد بوابة التحقق. ومصنّف الـ ABI الداخلي هو مرحلة NMBA باسم `NMBA-ABI`.

## البناء التدريجي (D-009، معتمد، الأولوية التالية)

يبدأ بعد التكليف الحالي: [الـ RFC](INCREMENTAL-RFC.md).
