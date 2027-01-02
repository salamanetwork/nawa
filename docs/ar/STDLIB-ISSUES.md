# ملاحظات المكتبة القياسية: جدول المشكلات

[English](../en/STDLIB-ISSUES.md) | [العربية](STDLIB-ISSUES.md)

الملاحظات الخمس والعشرون الناتجة عن العمل على المكتبات، أُعيد إنتاج كل منها ببرنامج صغير على مترجم
الـ commit ‏`1e29c2f` (اكتُشفت أول مرة على `c058b00`). يذكر عمود الدليل ما شوهد حينها، والمعلَّم بـ
"this milestone" تغيّر بعدها.

| # | الملاحظة | التصنيف | الدليل | المرحلة |
| --- | --- | --- | --- | --- |
| 1 | أعضاء ساكنة لـ class عام | قيد معماري | `Box of Int.make()` → `'Box' is not a generic function` | M4 |
| 2 | تحويل القيم العامة إلى نص | مدعوم وأُسيء فهمه | `"${x}"` works for generic `x`; `String(record)` is refused | M4 |
| 3 | وصول private بين instantiations | قيد معماري | `Box of String` reading `Box of Int`.v → private | M4 |
| 4 | وصول آمن بالفهرس | قيد معماري | `a[5]` is fatal by design; no `getOrNull` | M5 |
| 5 | حساب مفحوص | قيد معماري | overflow is fatal by design; no checked API | M3 |
| 6 | مساواة بنيوية للمجموعات | قيد معماري | `[1,2] == [1,2]` is refused | M5 |
| 7 | مفاتيح Float | قيد معماري | `Float cannot be a Map key` | M5 |
| 8 | دوال عامة ومقارِنات | مُصلَح سابقًا | callbacks work; some `T` must still be written | M2/M4 |
| 9 | استخراج `Any` مفحوص | مدعوم وأُسيء فهمه | `!=` in `requires` works; `x as Int` does not exist | M3 |
| 10 | تحميل المعاملات | قيد معماري | `a + a` on a record is refused | M7 |
| 11 | الصيغة العلمية وتحويل Float | عيب مؤكد | literal `1.5e10` is a parse error; `Float("inf")`, `"NaN"` are null | M3 |
| 12 | الكلمة `result` محجوزة | سلوك مقصود | names the returned value in `ensures` | - |
| 13 | صياغة العقود وأسماء الحقول | سلوك مقصود | `self.x` is required; a `;` after a clause gives a poor message | M3 |
| 14 | constructors ترمي خطأ | مدعوم وأُسيء فهمه | `throws` works on a constructor | - |
| 15 | وصول Map القابل لـ null | مدعوم وأُسيء فهمه | `m[k] ?? d` works | - |
| 16 | استيراد موديولات الحضانة | مُصلَح سابقًا | `--module-path` (this milestone) | M1 |
| 17 | توزيعة مترجم مثبتة | مُصلَح سابقًا | `BUILD-INFO.txt`, `SHA256SUMS` (this milestone) | M1 |
| 18 | سياسة المساحة الرسمية | سلوك مقصود | official names win over a module path | M1 |
| 19 | تعدد الـ constructors | قيد معماري | `duplicate member` | M5 |
| 20 | تعديل private لكائن آخر | سلوك مقصود | read allowed, write refused: `only the owner can change this` | - |
| 21 | عمليات String و Char | مدعوم وأُسيء فهمه | `c.code()`, `Char.from(n)`, `'a'` literals work | - |
| 22 | دوال الرياضيات | قيد معماري | no `sin`, `cos`, `atan2`, ... | M3 |
| 23 | ثوابت class المستوردة | مُصلَح سابقًا | works for local and official modules | - |
| 24 | الكلمة `of` محجوزة | سلوك مقصود | generic syntax | - |
| 25 | أصغر عدد سالب كحرفي | عيب مؤكد | `-9223372036854775808` and UInt64 above Int64 max: `integer is too large` | M3 |


## ما تغيّر بعد الجدول (M3)

| # | الآن |
| --- | --- |
| 5 | ‏`Math.checkedAdd` و `checkedSub` و `checkedMul` و `checkedDiv` و `checkedNeg` و `checkedToInt` تعطي `Int?` |
| 9 | الاستخراج بالتضييق: `if x is Int then` تجعل `x` من نوع `Int` بالداخل. لا يوجد cast |
| 11 | أرقام بالأس؛ و `Float(text)` تقرأ كل ما يُطبع به `Float` |
| 13 | تُقبل `;` بعد جملة العقد. و `self.x` ما زالت مطلوبة |
| 22 | ‏`sin` و `cos` و `tan` و `asin` و `acos` و `atan` و `atan2` و `isNaN` و `isInfinite` و `isFinite` |
| 25 | أصغر `Int` يُكتب كما هو؛ والأرقام الأكبر من أكبر `Int` هي `UnsignedInteger64` (الـ front end المكتوب بـ Nawa) |

## ما تغيّر بعد الجدول (M4 و M5)

| # | الآن |
| --- | --- |
| 1 | الأعضاء الساكنة لـ class عام تعمل: `Box of Int.make()` |
| 3 | كود الـ class العام يقرأ الخاص في نسخه الأخرى |
| 4 | ‏`getOr` و `getOrNull` و `tryGet` و `removeAtOrNull` |
| 10 | ‏`operator` في الـ classes والـ records (OPERATORS-RFC.md) |

## المراجعة الأخيرة (الـ commit ‏`31601b8`)

أعيد النظر في كل ملاحظة ببرنامج صغير على الـ front end المكتوب بـ Nawa، على الـ VM. والصفوف 16 و 17 و 23
تغطيها الاختبارات وسير عمل Dist بدلاً من ذلك.

| # | الآن | فُحصت بـ |
| --- | --- | --- |
| 1 | محلولة | `Box of Int.make()` تعطي 1 |
| 2 | محلولة | ‏`"${x}"` داخل دالة عامة |
| 3 | محلولة | class عام يقرأ instantiation أخرى |
| 4 | محلولة | ‏`getOr` و `getOrNull` و `tryGet`، و `Map.tryGet` |
| 5 | محلولة | ‏`Math.checkedAdd` تعطي null عند الفيض |
| 6 | محلولة | ‏`[1,2] == [1,2]` صحيحة |
| 7 | محلولة | ‏`-0.0` تجد المفتاح `0.0` |
| 8 | محلولة | ‏`T` تُستنتج من lambda وقيمة |
| 9 | تعمل؛ كانت سوء فهم | تضييق `Any` بـ `is`، ولا يوجد cast |
| 10 | محلولة | ‏`+` على record؛ ولا يُعاد تعريف `==` |
| 11 | محلولة | ‏`1.5e10`، وقراءة `inf` و `NaN` |
| 12 | مقصودة ولم تتغير | ‏`result` تبقى محجوزة |
| 13 | مقصودة ولم تتغير | ‏`self.x` مطلوبة، و `;` مقبولة |
| 14 | تعمل؛ كانت سوء فهم | الـ constructor يستطيع `throw` |
| 15 | تعمل؛ كانت سوء فهم | ‏`map[k] ?? d` |
| 16 | محلولة | ‏`--module-path` (‏`tests/module_path.rs`) |
| 17 | محلولة | ‏`BUILD-INFO.txt` و `SHA256SUMS` من Dist |
| 18 | مقصودة ولم تتغير | الأسماء الرسمية تغلب |
| 19 | محلولة | تعدد الـ constructors |
| 20 | مقصودة ولم تتغير | الكتابة في حقل خاص لكائن آخر مرفوضة |
| 21 | تعمل؛ كانت سوء فهم | ‏`code()` و `Char.from` (نوعها `Char?`) |
| 22 | محلولة | ‏`Math.sin` و `atan2` |
| 23 | محلولة | ثوابت الـ class المستوردة (‏`tests/module_path.rs`) |
| 24 | مقصودة ولم تتغير | ‏`of` تبقى محجوزة |
| 25 | محلولة | أصغر `Int` وأكبر `UnsignedInteger64` |
