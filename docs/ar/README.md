# كتاب Nawa

> **مؤرشف:** سجل تاريخي لا يُحدَّث، وقد يصف سلوكًا قديمًا. الحالي في [الفهرس](INDEX.md).

هذا الكتاب سجل لقصة المشروع، وقد يصف سلوكًا أقدم. التوثيق الحالي يبدأ من [الفهرس](INDEX.md).

| الفصل | جاوب على |
|---|---|
| [1. القصة والخريطة الزمنية](1-story.md) | الفكرة بدأت إزاي، ووصلنا هنا إزاي؟ |
| [2. المترجم من جوه](2-compiler.md) | بيشتغل إزاي؟ |
| [3. كتالوج الميزات](3-features.md) | عايز أعمل كذا، عندي كام أسلوب؟ |
| [4. الاستخدام والمستقبل](4-usage-future.md) | أشغّله إزاي، وحدوده إيه، ورايح فين؟ |
| [5. أسئلة وأجوبة وقاموس](5-qa.md) | لو حد سألني؟ |
| [6. سجل التحديثات](6-log.md) | آخر حاجة حصلت إيه؟ |
| [الملحق: دليل اللغة](GUIDE.md) | الشرح الكامل لكل ميزة |
| [Baseline](BASELINE.md) | نقطة الرجوع وأنواع الاختبارات |
| [Profiling](PROFILE.md) | مترجم Nawa بطيء ليه، وبقد إيه؟ |
| [NIR Module](NIR-MODULE.md) | تجربة: واجهة Nawa تكتب NIR و Rust يشغّله، ونتائجها |
| [تصميم الـ REPL](REPL-DESIGN.md) | REPL على واجهة Nawa: التصميم والسلوك والقياس |
| [RFC: ‏NAWA Systems](RFC-SYSTEMS.md) | القرار المعتمد لميزات الأنظمة |
| [خارطة الطريق المعتمدة](ROADMAP.md) | القرارات والمراحل وحالتها |
| [التمثيل الـ native](NATIVE-REPRESENTATION.md) | المؤشر و Slice قيمًا، وأين يُحجز object، والقياس |
| [نموذج الذاكرة](MEMORY-MODEL.md) | الأمان، و `unsafe`، وحدود الفاحص |
| [المصفوفات](ARRAYS.md) | مواصفة المرحلة 2 |
| [المتغيرات](VARIABLE-SYSTEM.md) | `let` و `auto` و `mut` و `Unknown` |
| [المعاملات](PARAMETER-SYSTEM.md) | الموجود والمطلوب |
| [توسيع الدوال](FUNCTION-EXTENSIONS.md) | RFC |
| [Attributes](ATTRIBUTES.md) | مقترح |
| [Optional Semicolons](OPTIONAL-SEMICOLONS.md) | مواصفة الـ parser |
| [Ownership و Borrowing](OWNERSHIP.md) | الملكية والاستعارة وما يُرفض |
| [الـ Backend](BACKEND.md) | المعمارية وما ينقصها |
| [NAWA Systems](SYSTEMS.md) | المؤشرات و Slice و `unsafe` وفحص الذاكرة واستدعاء C |
| [AI Handoff](AI-HANDOFF.md) | ملف استشارة لـ AI تاني: الوضع والقصور والقرارات |

**لو وقتك قليل:** ابدأ بفصل 5، وبعدين 2.

**النسخة PDF:** `Nawa-book.pdf` في نفس الفولدر. بتتعمل من الملفات دي بـ `python3 docs/ar/build-pdf.py`
(محتاج Python فيه `markdown`، وبرنامج Chrome، و `mmdc` للرسومات). عدّل في ملفات الـ markdown مش في الـ PDF.

**قاعدة المشروع:** أي خطوة شغل جديدة بتحدّث الفصول اللي اتأثرت، وسجل التحديثات، والـ PDF.
