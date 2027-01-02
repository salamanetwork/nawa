# وثائق التصميم (RFCs والقرارات)

[English](../en/RFC-INDEX.md) | [العربية](RFC-INDEX.md)

## الحالات

‏Proposed (مقترح)، Approved (معتمد)، Experimental (تجريبي)، Implemented (منفذ)، Partially implemented (منفذ جزئيًا)، Deferred (مؤجل)، Superseded (حل غيره محله)، Rejected (مرفوض). المتطلب المعتمد لا يُحذف بصمت، والوثيقة المستبدلة تُعلَّم Superseded وتشير إلى خليفتها.

## قالب المقترح الجديد

‏Title، Status، Motivation، Syntax، Semantics، Alternatives، Compatibility، Safety، Implementation، Testing، Limitations، Open questions، Commits.

## الوثائق

| الوثيقة | الحالة | commits التنفيذ |
| --- | --- | --- |
| [الملكية والاستعارة](OWNERSHIP.md) | منفذ جزئيًا (المراحل 3 إلى 6، معتمدة) | 90decfd، 1ac52f2، 95d2583، 296cefa، da5f1a2، c10aabf |
| [‏Reborrowing](REBORROWING-RFC.md) | مقترح، غير معتمد | لا يوجد |
| [العقود على دوال الـ buffers](CONTRACTS-RFC.md) | مقترح، غير معتمد | لا يوجد |
| [استثناء ربط للـ runtime](RUNTIME-EXCEPTION-RFC.md) | مقترح، غير معتمد | لا شيء |
| [الاقتراح الأول للاثنين](OWNERSHIP-NEXT.md) | مستبدَل | لا يوجد |
| [‏FFI المرحلة 1](FFI-RFC.md) و [‏C ABI](FFI-ABI.md) و [الخطة](FFI-PLAN.md) | مقبول ومغلق | `tests/native` |
| [‏FFI المرحلة 2: الـ exports](EXPORTS-RFC.md) و [الخطة](EXPORTS-PLAN.md) | مُنفَّذ (تجريبي)، بانتظار المراجعة المستقلة | `tests/library.rs` |
| [المصفوفات](ARRAYS.md) | منفذ جزئيًا | 4e469d6 |
| [المتغيرات](VARIABLE-SYSTEM.md) | منفذ | git history |
| [المعاملات](PARAMETER-SYSTEM.md) | منفذ (‏`take`/`borrow` في الملكية) | git history |
| [Attributes والتحذيرات](ATTRIBUTES.md) | منفذ جزئيًا | git history |
| [الفاصلة الاختيارية](OPTIONAL-SEMICOLONS.md) | منفذ | git history |
| [الـ formatter](FORMATTER-SPEC.md) | مقترح | لا يوجد |
| [توسيع الدوال](FUNCTION-EXTENSIONS.md) | تجريبي | git history |
| [NAWA Systems](SYSTEMS.md) | منفذ (‏native على x86-64) | git history |
| [نموذج الذاكرة](MEMORY-MODEL.md) | منفذ (مرجع) | |
| [التمثيل الـ native](NATIVE-REPRESENTATION.md) | منفذ، وتشخيص الملكية معتمد | git history |
| [NIR](NIR.md) | منفذ | git history |
| [NIR module](NIR-MODULE.md) | منفذ | git history |
| [تصميم الـ REPL](REPL-DESIGN.md) | منفذ | git history |
| [مواقع المصدر](SOURCE-LOCATIONS-RFC.md) | منفذ (أعمدة وقت التشغيل غير مشمولة) | e24fc35, 38a6ce7 |
| [Backend](BACKEND.md) | معتمد، لم يبدأ | |
| [الـ encapsulation](ENCAPSULATION-RFC.md) | نُفّذ الخيار A: [التعريفات الخاصة](VISIBILITY.md) | |
| [قصر الإنشاء على الموديول](CONSTRUCTOR-VISIBILITY-RFC.md) | معتمد ومنفَّذ | `tests/newfront/moduleonly.nw` |
| [الثبات](IMMUTABILITY-RFC.md) | نُفّذ الخيار A: [عروض القراءة فقط](READ-ONLY.md) | |
| [خارطة NUCA](NUCA-ROADMAP.md) | مقترحة (مسجّلة فقط) | |
| [السلوك](SEMANTICS.md) | مرجع ملزم | |
| [قيم الدوال: نقاط تصميم مفتوحة](CALLBACK-CONTRACTS-RFC.md) | معتمد؛ الـ callbacks المتزامنة منفَّذة | `tests/foreign_callbacks.rs` |
| [FFI Phase 3: الـ callbacks مع C](FFI-CALLBACKS-RFC.md) | معتمد؛ الـ callbacks المتزامنة منفَّذة | `tests/foreign_callbacks.rs` |
| [نظام generics واحد](GENERICS-RFC.md) | معتمد؛ منفَّذ جزئياً (انظر جدوله) | `tests/newfront/generics.nw` |
| [الـ generics التي تحتاج إلى أنواع التعبيرات](GENERICS-INFERENCE-RFC.md) | مُنفَّذ، والقبول النهائي ينتظر مراجعة القياسات | `b3ef8e8` وما قبله |
| [عوامل أنواع البرنامج](OPERATORS-RFC.md) | معتمد ومنفَّذ | `tests/newfront/operators.nw` |
| [امتدادات الأنواع](TYPE-EXTENSIONS.md) | منفَّذة: الـ methods، والـ classes العامة، والدوال الـ static، والـ methods كقيم | `tests/newfront/extendtypes.nw`، `extensions.nw` |
| [D-007 ‏NFAT: أنواع الـ ABI الأجنبية](NFAT-RFC.md) | Approved، غير منفذة | الـ fixtures فقط: `tests/nfat` |
| [D-009: البناء التدريجي](INCREMENTAL-RFC.md) | معتمد، لم يبدأ | لا يوجد |
| [خارطة الطريق](ROADMAP.md) | معتمدة | |

## سجلات تاريخية (بالعربي فقط، محفوظة ولا تُحدَّث)

| الوثيقة | ما كانت | حالتها اليوم |
| --- | --- | --- |
| [الخارطة القديمة 0.3 إلى 1.0](../ROADMAP.md) | أول خطة | Superseded بـ [خارطة الطريق](ROADMAP.md) |
| [مواصفة 0.4](../spec/0.4.md) | إضافات 0.4 المعتمدة | منفذة، والدليل هو الحالي |
| [الأساسات](../FOUNDATIONS.md) | قرارات LLVM و bootstrapping | منفذة |
| [LLVM المرحلة 3](../LLVM.md) و[4](../M4.md) و[5](../M5.md) | خطط البناء الـ native | منفذة |
| [RFC: ‏NAWA Systems](RFC-SYSTEMS.md) | القرار المعتمد | منفذ، انظر [Systems](SYSTEMS.md) |
| [تجربة الـ module](NIR-MODULE-POC.md) | إثبات الفكرة والقياسات | Superseded بـ [NIR module](NIR-MODULE.md) |
| [Baseline](BASELINE.md) و[Profiling](PROFILE.md) و[AI hand-off](AI-HANDOFF.md) | لقطات من وقتها | تاريخية |
| [الكتاب، الفصول 1 إلى 6](README.md) | قصة المشروع | تاريخي، وقد يصف سلوكًا أقدم |
