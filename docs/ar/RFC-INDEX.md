# وثائق التصميم (RFCs والقرارات)

[English](../en/RFC-INDEX.md) | [العربية](RFC-INDEX.md)

## دورة الحياة

معرّف هذه العملية: RFC-LIFECYCLE.

| الحالة | معناها |
| --- | --- |
| مقترح | مكتوب، ولا يُنفَّذ |
| معتمد | اعتمده المالك أو المراجع، ولم يُنفَّذ بعد |
| منفذ جزئيًا | يعمل بعض النطاق المعتمد أو الموصوف، والوثيقة تحدده |
| منفذ | يعمل وله اختبارات، ولم تقبله المراجعة بعد |
| متحقق منه ومقبول | منفذ ومتحقق منه ومقبول في المراجعة |
| مؤجل | أُرجئ لأنه يحتاج شيئًا قبله |
| مستبدل أو مرفوض | محفوظ للتاريخ، ويشير إلى خليفته إن وُجد |

المعرّف لا يتغير ولا يُعاد استعماله. والمتطلب المعتمد لا يُحذف في صمت. و«—» تحت «تاريخ الاعتماد» تعني أن التاريخ لم
يُسجَّل، لا أنه لم يُعتمد. وتُسجَّل التواريخ من الآن.

## قالب المقترح الجديد

‏Identifier، Title، Status، Depends on، Approval date، Motivation، Syntax، Semantics، Alternatives،
Compatibility، Safety، Implementation، Testing، Limitations، Open questions، Commits.

## الوثائق

| المعرّف | الوثيقة | الحالة | يعتمد على | تاريخ الاعتماد | الـ commits والأدلة |
| --- | --- | --- | --- | --- | --- |
| OWN | [الملكية والاستعارة (المراحل 3 إلى 6)](OWNERSHIP.md) | متحقق منه ومقبول | — | — | 90decfd 1ac52f2 95d2583 296cefa da5f1a2 c10aabf |
| REBORROW | [Reborrowing](REBORROWING-RFC.md) | مقترح | OWN | — | — |
| BUF-CONTRACTS | [العقود على دوال الـ buffers](CONTRACTS-RFC.md) | مقترح | OWN | — | — |
| NACS | [نظام العقود المتقدم](NACS-RFC.md) | مقترح | OWN, CALLBACKS | — | — |
| RUNTIME-EXC | [استثناء ربط للـ runtime](RUNTIME-EXCEPTION-RFC.md) | مقترح | — | — | — |
| OWN-NEXT | [الاقتراح الأول للملكية](OWNERSHIP-NEXT.md) | مستبدل أو مرفوض | — | — | — |
| FFI-1 | [FFI المرحلة 1](FFI-RFC.md) | متحقق منه ومقبول | — | — | `tests/native` |
| FFI-2 | [FFI المرحلة 2: الـ exports](EXPORTS-RFC.md) | منفذ | FFI-1 | — | `tests/library.rs` |
| FFI-3 | [FFI المرحلة 3: الـ callbacks المتزامنة](FFI-CALLBACKS-RFC.md) | منفذ | FFI-1 | — | `tests/foreign_callbacks.rs` |
| CALLBACKS | [قيم الدوال](CALLBACKS.md) | منفذ جزئيًا | — | — | `tests/callbacks.rs`, `tests/newfront/genericvalues.nw` |
| CALLBACK-OPEN | [قيم الدوال: نقاط التصميم المفتوحة](CALLBACK-CONTRACTS-RFC.md) | مقترح | CALLBACKS | — | — |
| GENERICS | [نظام generics واحد](GENERICS-RFC.md) | منفذ جزئيًا | — | — | `tests/newfront/generics.nw` |
| GEN-INFER | [الاستنتاج الذي يحتاج أنواع التعبيرات](GENERICS-INFERENCE-RFC.md) | منفذ | GENERICS | 2027-01-02 | b3ef8e8 e4e9bdb |
| D-002 | [دوال الخصائص (`with`)](GENERICS-AND-CONSTRUCTORS.md) | منفذ | — | — | dec332b, `tests/newfront/accessors.nw` |
| D-004 | [نظام الـ constructors](GENERICS-AND-CONSTRUCTORS.md) | منفذ | GENERICS | 2027-01-02 | 237553a 3c647c3 4596571, `tests/newfront/constructors.nw`, `superctor.nw`, `initorder.nw` |
| CTOR-MODULE | [قصر الإنشاء على الموديول](CONSTRUCTOR-VISIBILITY-RFC.md) | منفذ | D-004 | — | 462c115, `tests/newfront/moduleonly.nw` |
| NUMIS | [الموديولات والاستيراد](IMPORTS.md) | منفذ | — | 2027-01-02 | 4090861 df1c7fe 3e7c78f 569ee1e, `tests/newfront/imports.nw`, `reexports.nw` |
| NMTES | [امتدادات الموديولات والأنواع](TYPE-EXTENSIONS.md) | منفذ | NUMIS | 2027-01-02 | 9f06432 f31f111, `tests/newfront/extensions.nw` |
| OPERATORS | [عوامل أنواع البرنامج](OPERATORS-RFC.md) | منفذ جزئيًا | — | — | 5faf64b d00a3aa, `tests/newfront/operators.nw` |
| ENCAPS | [الـ encapsulation، الخيار A](ENCAPSULATION-RFC.md) | منفذ | — | — | `tests/private.rs` |
| IMMUT | [عروض القراءة فقط، الخيار A](READ-ONLY.md) | منفذ | — | — | 4596571, `tests/readonly.rs` |
| ARRAYS | [المصفوفات](ARRAYS.md) | منفذ جزئيًا | — | — | 4e469d6 |
| VARS | [المتغيرات](VARIABLE-SYSTEM.md) | منفذ | — | — | git history |
| PARAMS | [المعاملات](PARAMETER-SYSTEM.md) | منفذ | OWN | — | git history |
| ATTRS | [Attributes والتحذيرات](ATTRIBUTES.md) | منفذ جزئيًا | — | — | git history |
| SEMI | [الفاصلة الاختيارية](OPTIONAL-SEMICOLONS.md) | منفذ | — | — | `tests/multiline.rs` |
| FORMATTER | [الـ formatter](FORMATTER-SPEC.md) | مقترح | — | — | — |
| FUNC-EXT | [توسيع الدوال (تجريبي)](FUNCTION-EXTENSIONS.md) | منفذ | — | — | git history |
| SYSTEMS | [NAWA Systems (‏native على x86-64)](SYSTEMS.md) | منفذ | — | — | git history |
| MEMORY | [نموذج الذاكرة (مرجع)](MEMORY-MODEL.md) | منفذ | — | — | — |
| NATIVE-REP | [التمثيل الـ native](NATIVE-REPRESENTATION.md) | منفذ | — | — | git history |
| NIR | [NIR](NIR.md), [صيغة الـ module](NIR-MODULE.md) | منفذ | — | — | git history |
| REPL | [تصميم الـ REPL](REPL-DESIGN.md) | منفذ | — | — | `tests/repl` |
| LOCATIONS | [مواقع المصدر](SOURCE-LOCATIONS-RFC.md) | منفذ جزئيًا | — | — | e24fc35 38a6ce7 |
| BACKEND | [واجهة الـ back end](BACKEND.md) | معتمد | — | — | — |
| NMBA | [اتجاه تعدد الـ back ends](BACKEND.md) | مقترح | BACKEND | — | — |
| NUCA | [خارطة NUCA](NUCA-ROADMAP.md) | مقترح | — | — | — |
| D-007 | [NFAT: أنواع الـ ABI الأجنبية](NFAT-RFC.md) | معتمد | FFI-1 | — | fixtures: `tests/nfat` |
| D-009 | [البناء التدريجي](INCREMENTAL-RFC.md) | معتمد | — | 2027-01-02 | — |
| SEMANTICS | [السلوك (مرجع ملزم)](SEMANTICS.md) | معتمد | — | — | — |
| ROADMAP | [خارطة الطريق](ROADMAP.md) | معتمد | — | — | — |

خطط الـ FFI والـ C ABI: ‏[ABI](FFI-ABI.md) و [خطة المرحلة 1](FFI-PLAN.md) و [خطة الـ exports](EXPORTS-PLAN.md).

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
