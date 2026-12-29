# خارطة طريق NAWA المعتمدة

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
| **Target Data Layout** (غير x86-64) | لم يُنفَّذ: عرض العنوان `i64`. ينتقل مع طبقة target في 6.1 ما لم يُطلب قبلها |
| حقول class/record تحمل المؤشر مُعلَّبًا | مرحلي: الكتابة تحجز |

## المرحلة 2: نظام المصفوفات — جارية (2.1 تمت)

المواصفة: [ARRAYS](ARRAYS.md). ‏2.1 (`Array with depth`) ثم 2.2 (المستطيلة) ثم 2.3 (تخزين compact) ثم 2.4 (API و views).

## المرحلة 3: Ownership و Borrowing — لم تبدأ

مسودة الـ RFC: ‏[OWNERSHIP](OWNERSHIP.md). ‏3.1 المواصفة، ‏3.2 buffers مملوكة و move، ‏3.3 borrowing وفاحصه، ‏3.4 المصفوفات والتكامل، ‏3.5 non-lexical lifetimes عند الحاجة.

## المرحلة 4: ‏FFI و Freestanding

موجود: استيراد دوال C، وربط مكتبات ثابتة ومشتركة وملفات object. باقي: CString و buffers، و export، و object files، و callbacks، و struct بالقيمة، و Freestanding.

## المرحلة 5: المكتبة القياسية

الموجود: Core و IO و Math و File و Text و Decimal و Set و Types و Memory و Result و Process و Path و Directory و Env و Time و Random و Json و Event و Tasks. الناقص: Collections و Numerics و Net و Http و Security و Data و System. أول مشروع تطبيقي: **NAWA Network & Automation Toolkit** من NetAudit.

## المرحلة 6: الاستقلال

Backend Interface، ثم backend ‏x86-64، ثم object writers (ELF و PE/COFF)، ونقل الـ runtime و GC تدريجيًا، ثم linker.

## المرحلة 7: المنظومة

Package manager، و LSP و formatter و linter و debugger، ثم الويب والحسابات العلمية و AI و MCP و Embedded و IoT.

## المكتبات المستهدفة

بجانب الموجود: Collections و Numerics (vectors و matrices و tensors وإحصاء، ثم sparse) و Encoding و Xml و Csv و Compression و Net (TCP و UDP و DNS) و Http و Security (بتطبيقات مدققة) و Data و System و Test و Concurrent و Logging و Diagnostics و Embedded. لا تُعاد تسمية الموجود ولا تُكرر.

## الوثائق

موجود: GUIDE و NIR و SEMANTICS و SYSTEMS و FOUNDATIONS، و[التمثيل الـ native](NATIVE-REPRESENTATION.md) و[نموذج الذاكرة](MEMORY-MODEL.md) و[المصفوفات](ARRAYS.md) و[الملكية](OWNERSHIP.md) و[الـ backend](BACKEND.md).

ناقص: Language Specification، و Type System، و ABI/FFI، و Runtime و GC Architecture، و Standard Library Reference، و Bootstrapping و Contribution و Testing و Developer guides، و ADRs، وسياسة التوافق. الترخيص لا يتغير إلا بقرار المالك.
