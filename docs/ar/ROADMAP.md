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

**يحتاج قرار المالك:** breaking change، تغيير syntax متفق عليه، استبدال نموذج الذاكرة، تبعية خارجية إلزامية، تغيير ضمانات الأمان، حذف مكون بلا بديل، قرار معماري كبير غير مغطى.

**كل مجموعة عمل:** تنفيذ، اختبارات (ومنها bootstrap عند الحاجة)، CI على Windows و Linux، قياس عند التأثير على الأداء، توثيق، commit مستقل، تقرير قصير.

## المرحلة 1: أساس الأنظمة

| البند | الحالة |
| --- | --- |
| `Pointer` و `RawPointer` و `Slice` و `?`، و `unsafe`، والذاكرة اليدوية | موجود |
| `native record` وتخطيط C و `--check-memory` و `external function` | موجود |
| null Slice مقابل Slice فارغة | موجود ومختبر |
| منع الرجوع الصامت لمترجم Rust | تم |
| `--link` في `nawa build` و `nawac` | تم |
| `offset` لا يصنع مؤشرًا عنوانه 0 | تم |
| تعارض توثيق `?` داخل `native record` | تم |
| **تمثيل unboxed بلا GC** (مؤشر 8 bytes، ‏Slice ‏16) | **لم يبدأ التنفيذ** (التصميم أدناه) |
| رسائل رفض أوضح في VM و REPL | جزئي |

### تصميم التمثيل unboxed

اليوم كل مؤشر أو Slice هو `record` يكتبه `selfhost/Pointers.nw`، فإنشاؤه يحجز object. الهدف:

- في NIR نوع قيمة: المؤشر `i64`، والـ Slice ‏`{i64, i64}`. ‏`?` بنفس التمثيل، و null = أصفار.
- ليست مراجع للـ GC: لا roots ولا تتبع.
- methods تصير نداءً مباشرًا يأخذ القيمة، بلا vtable ولا constructor.
- **عند الحدود العامة** (عنصر في `Array` أو `Map`، و `Tuple`، و `Any`) تُعلَّب في الـ `record` الحالي. فتبقى المساواة والطباعة كما هي. الحجز هنا مسموح: ليس عملية مؤشر بسيطة.
- حقل `record` أو class يأخذ خانة أو خانتين، مثل `Int?` اليوم.
- مواضع الشغل: `llvmType` و `llvmSlots` و `llvmIsReference` و `pass`/`take`/`shown`/`wrap` في `selfhost/Llvm.nw`، وبناء القيمة واستدعاء methods في `selfhost/Lower.nw`، ووصف الحقول في الـ runtime.
- الخطر الأساسي: object مُعلَّب مؤقت لا يراه الـ GC أثناء نداء يحجز. يلزم له root، واختبارات ضغط.
- القبول: اختبارات native الحالية كما هي، وعداد الحجز لا يزيد في حلقة `at`/`offset`/slicing، و `tests/native` تشمل كل حدود التعليب مع GC.

## المرحلة 2: المصفوفات متعددة الأبعاد — لم تبدأ

`Array with depth`، ثم المستطيلة (rank ثابت للنوع، والأحجام وقت التشغيل)، فحوص overflow، و VM و native، ثم تخزين compact للأعداد.

## المرحلة 3: Ownership و Borrowing — لم تبدأ

RFC أولًا، ثم نطاق محدود: buffers مملوكة، ومقابض موارد، و Slices مقترضة.

## المرحلة 4: ‏FFI و Freestanding

موجود: استيراد دوال C، وربط مكتبات ثابتة ومشتركة وملفات object. باقي: CString و buffers، و export، و object files، و callbacks، و struct بالقيمة، و Freestanding.

## المرحلة 5: المكتبة القياسية

الموجود: Core و IO و Math و File و Text و Decimal و Set و Types و Memory و Result و Process و Path و Directory و Env و Time و Random و Json و Event و Tasks. الناقص: Collections و Numerics و Net و Http و Security و Data و System. أول مشروع تطبيقي: **NAWA Network & Automation Toolkit** من NetAudit.

## المرحلة 6: الاستقلال

Backend Interface، ثم backend ‏x86-64، ثم object writers (ELF و PE/COFF)، ونقل الـ runtime و GC تدريجيًا، ثم linker.

## المرحلة 7: المنظومة

Package manager، و LSP و formatter و linter و debugger، ثم الويب والحسابات العلمية و AI و MCP و Embedded و IoT.

## وثائق ناقصة

Language Specification، و Type System، و Memory Model، و ABI، و Backend Interface، و Runtime Architecture، و Contribution و Testing guides، و ADRs، وسياسة التوافق. الموجود: GUIDE و NIR و SEMANTICS و SYSTEMS و FOUNDATIONS.
