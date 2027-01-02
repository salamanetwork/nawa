# توثيق NAWA

[English](../en/INDEX.md) | [العربية](INDEX.md)

النسخة الإنجليزية هي المرجع، ولكل صفحة مقابل عربي كامل.

## البداية

- [البداية](GETTING-STARTED.md): التثبيت والبناء والتوزيع وحل المشاكل
- [سطر الأوامر](CLI.md)

## اللغة

- [الدليل](GUIDE.md): جولة بالأمثلة
- [المرجع](REFERENCE.md): القواعد
- [السلوك](SEMANTICS.md): ما يتطابق فيه الـ back ends
- [تعليقات التوثيق](DOCUMENTATION-COMMENTS.md) · [بيانات التوثيق](DOCUMENTATION-METADATA.md)
- [مواقع المصدر ورسائل الأخطاء](SOURCE-LOCATIONS.md) · [ربط الأدوات](TOOLING-INTEGRATION.md)
- [المكتبة القياسية](STDLIB.md)
- [الأنواع العامة والـ constructors](GENERICS-AND-CONSTRUCTORS.md) · [المساواة](EQUALITY.md) · [البناء التدريجي (D-009)](INCREMENTAL-RFC.md) · [الاستيراد](IMPORTS.md) · [الموديولات التجريبية (`--module-path`)](MODULE-PATH.md) · [تسليم المكتبة القياسية](STDLIB-HANDOFF.md) ·
  [جدول المشكلات](STDLIB-ISSUES.md) · [سجل التقدم](PROGRESS.md)
- [المصفوفات](ARRAYS.md) · [المتغيرات](VARIABLE-SYSTEM.md) · [المعاملات](PARAMETER-SYSTEM.md) ·
  [Attributes](ATTRIBUTES.md) · [الفاصلة الاختيارية](OPTIONAL-SEMICOLONS.md) ·
  [توسيع الدوال](FUNCTION-EXTENSIONS.md)

## الذاكرة والأنظمة

- [نموذج الذاكرة](MEMORY-MODEL.md)
- [الملكية والاستعارة](OWNERSHIP.md)
- [‏Reborrowing (اقتراح)](REBORROWING-RFC.md)
- [العقود على دوال الـ buffers (اقتراح)](CONTRACTS-RFC.md)
- [NAWA Systems](SYSTEMS.md): المؤشرات و Slice و `unsafe` و FFI
- [التمثيل الـ native](NATIVE-REPRESENTATION.md)
- [‏FFI المرحلة 1](FFI-RFC.md) · [‏C ABI](FFI-ABI.md) · [خطة FFI](FFI-PLAN.md)
- [مكتبات لـ C: ‏exports](EXPORTS-RFC.md) · [الخطة](EXPORTS-PLAN.md) · [مثال](../../examples/clibrary/README.ar.md)

## من الداخل

- [المعمارية](ARCHITECTURE.md)
- [NIR](NIR.md) · [NIR module](NIR-MODULE.md) · [تصميم الـ REPL](REPL-DESIGN.md) · [Backend](BACKEND.md)

## المشروع

- [خارطة الطريق](ROADMAP.md) · [وثائق التصميم](RFC-INDEX.md) · [الاختبارات](TESTING.md) ·
  [القاموس](GLOSSARY.md)
- [المساهمة](../../CONTRIBUTING.ar.md) · [سجل التغييرات](../../CHANGELOG.ar.md) ·
  [الأمان](../../SECURITY.ar.md)
- [كتاب Nawa (تاريخي)](README.md)
- [أرشيف المستندات التاريخية](../en/history/README.md)
- [الكتاب (PDF)](Nawa-book.pdf)
- [دليل أسلوب NAWA](NAWA-STYLE-GUIDE.md) (السطور الطويلة؛ 125 حرفًا افتراضيًا)
- [مواصفة الـ formatter (مقترحة)](FORMATTER-SPEC.md)
- [الترخيص](LICENSING.md)
- [سياسة التوثيق والنشر](PUBLISHING.md)
- [أعمال المترجم والـ runtime التي كشفتها Regex](CRW-REPORT.md)
- [التعريفات الخاصة](VISIBILITY.md)
- [عروض القراءة فقط](READ-ONLY.md)
- [الـ callbacks (قيم الدوال)](CALLBACKS.md)
- [‏NACS: العقود المتقدمة (مقترح)](NACS-RFC.md)
- [FFI Phase 3: الـ callbacks مع C](FFI-CALLBACKS-RFC.md)
- [نظام generics واحد](GENERICS-RFC.md)
- [الـ generics التي تحتاج إلى أنواع التعبيرات](GENERICS-INFERENCE-RFC.md)
- [عوامل أنواعك](OPERATORS-RFC.md)
- [امتدادات الأنواع](TYPE-EXTENSIONS.md)
- [رؤية الـ constructors](CONSTRUCTOR-VISIBILITY-RFC.md)
- [التحقق على Regex](REGEX-VALIDATION.md)
- دراسات: [الـ encapsulation](ENCAPSULATION-RFC.md) · [الثبات](IMMUTABILITY-RFC.md) ·
  [خارطة NUCA](NUCA-ROADMAP.md)
- [استثناء ربط للـ runtime (مقترح)](RUNTIME-EXCEPTION-RFC.md)
