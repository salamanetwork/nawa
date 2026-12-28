# تجربة معمارية: NIR Module من مترجم Nawa إلى الـ VM (الدفعة الثالثة)

> تجربة (PoC) محدودة للبديل A. لا تغيّر مسارات `run` و `build` و `nawac` والـ Bootstrapping.

## 1. ما تم بناؤه

```
file.nw ──► واجهة Nawa (Loader → checker → NIR) ──► file.nwm ──► Rust: قراءة → verify → bytecode → VM
            selfhost/module.nw                                     nawa run-module
```

| الملف | الدور |
|---|---|
| `selfhost/ModuleWriter.nw` | كتابة الـ NIR كملف Module |
| `selfhost/module.nw` | أمر الترجمة (كلمة `time` في الآخر تطبع زمن كل مرحلة) |
| `src/module.rs` | القراءة والتحقق وتوليد الـ Bytecode |
| `nawa run-module` | التشغيل (`NAWA_TIMINGS=1` يطبع زمن التحميل) |
| `examples/module_poc/poc.nw` | برنامج العرض |
| `tests/module.rs` | اختبار دائم: نفس الناتج والخطأ والـ exit code |

```
nawa selfhost/module.nw lib/Nawa examples/module_poc/poc.nw poc.nwm
nawa run-module poc.nwm
```

للتراجع: احذف هذه الملفات وسطري `mod module` و `run-module` من `src/main.rs`، وقياس الـ Module من `tools/bench.py`.

## 2. شكل الملف (النسخة 1)

نص، عنصر في كل سطر، والحقول مفصولة بـ tab:

```
nawa-module   1
file          path/to/main.nw
function      name   params   returns
regs          i64    str      ...
local         total  i64
block
i             line   target   operation   arguments...
end           line   jump|branch|ret|missingreturn ...
end-module    عدد الدوال
```

- النسخة المختلفة تُرفض برسالة واضحة.
- الملف مدخل غير موثوق: كل رقم يُفحص، ثم يمر على `verify::module` الموجود.
- الاستدعاء بالاسم، و Rust يحوّله إلى رقم.
- تُكتب فقط الدوال التي يصل إليها البرنامج.

## 3. النتائج

- برنامج العرض: نفس الناتج، وخطأ `division by zero` يشير إلى السطر 27 مع سلسلة الاستدعاء.
- على برامج المشروع والاختبارات الصغيرة (82 برنامجًا): **44 متطابقة تمامًا، 0 مختلفة، 38 مرفوضة** برسالة `not yet`.
- أسباب الرفض: classes (أغلبها)، و function types، و tuples، و `try`.
- 4000 ملف معدّل عشوائيًا (مرتين): لا يوجد panic ولا انهيار. الحالات التي تجاوزت المهلة ملفات ظلت صالحة وصارت حلقة لا تنتهي.
- اختلاف وحيد وُجد وعولج: وسائط `main` عند Nawa استدعاء `native args`، وعند Rust تعليمة `Args`. القارئ يترجمها.

## 4. القياسات (Linux، جهازان core، الوسيط بالثانية، من `tools/bench.py`)

| | demo (40 سطرًا) | 300 دالة (2700 سطر) |
|---|---|---|
| المسار الحالي `nawa file.nw` | 0.004 | 0.020 |
| Module: واجهة Nawa على الـ VM | 0.297 | 2.109 |
| Module: واجهة Nawa native | 0.024 | 0.578 |
| Module: `run-module` | 0.002 | 0.024 |
| **المجموع (VM)** | 0.299 | 2.133 |
| **المجموع (native)** | 0.026 | 0.602 |

تفصيل الواجهة native على البرنامج الكبير (تشغيل واحد، والأرقام تتذبذب على هذا الجهاز):
تحميل ~310ms، checker ~90ms، lowering ~70ms، كتابة ~170ms (400KB).
قراءة الملف في Rust ~6ms، و verify مع توليد الـ bytecode ~4ms.
أرقام Windows تظهر في workflow الـ Bench.

**الخلاصة:** الفاصل (الملف) نفسه رخيص في جهة Rust. التكلفة في الواجهة: أبطأ من واجهة Rust بنحو 6 إلى 30 مرة حتى وهي native.

## 5. البيانات المطلوبة لاحقًا

| الميزة | المطلوب إضافته للـ Module |
|---|---|
| Classes / Records | الحقول وأنواعها، الـ vtable، الأب، record، الواجهات، جدول أسماء الدوال (لاستدعاء الواجهة)، `shapes` للطباعة، `class_sets` لـ `is` و `catch`، وأنواع `obj` و `iface` |
| Classes المكتبة | `Error` و `Set` وغيرها تُكتب كأي class |
| Generics | غالبًا لا شيء إضافي: النسخ تُصنع قبل NIR. يكفي أسماء فريدة للنسخ. الـ templates تلزم فقط لو صار هناك ترجمة منفصلة |
| Contracts | `requires` و `ensure` و `assert` منقولة ومختبرة. يبقى `invariant`: دالة الفحص لكل class و `CheckInvariant` |
| Statics | قائمة (الاسم والنوع)، `loadstatic` و `storestatic`، ومكان تهيئة كل واحد داخل script |
| Tests | أسماء الاختبارات ودالة بدء لكل اختبار. الكاتب يحذف ما لا يصل إليه script، فتجب إضافتها كجذور |
| Exceptions | `Invoke` و `Throw` و `Rethrow` و `Caught` و `HoldTrace`، وتعتمد على class `Error` |
| Function values / Tuples | قراءة أنواع `fn` و `tuple` (التعليمات نفسها موجودة) |
| السلامة | `verify` لا يفحص توقيع الـ natives: الخطأ يظهر وقت التشغيل (بدون panic). يلزم جدول توقيعات قبل الاعتماد الرسمي |

## 6. تقييم NodeId

الوضع الحالي:

- Rust يحدد التعبير بعنوانه في الذاكرة (`*const Expr`): هوية حقيقية، لكنها تعتمد على ثبات الشجرة.
- Nawa يحدده **بنصه** داخل نص الجملة المحيطة (ومعه رقم السطر). جملتان متطابقتان على نفس السطر تأخذان نفس المفتاح.

### خطأ حقيقي موجود من قبل (ليس من التجربة)

```
function main() as Void if true then var total as Int32 = 1; total += 5; echo! total; end if true then var total as Int = 4000000000; total += 5; echo! total; end end
```

مترجم Rust يطبع `6` ثم `4000000005`. أما مترجم Nawa (`nawac` والـ Module) فيطبّق فحص `Int32` على المتغير الثاني ويفشل.
الحالة نادرة (تحتاج جملتين متطابقتين على سطر واحد)، لكنها خطأ صحة. **لم يتم إصلاحه بعد.**

### المقترح (محدود)

رقم فريد لكل **جملة** (`Stmt`) وليس لكل تعبير، يُعطى بعد فك الـ macros ونسخ الـ generics، ويصير المفتاح: رقم الجملة + نص التعبير.

- يصلح الخطأ، ولا يغيّر منطق الـ checker.
- يلغي كتابة نص الجملة كاملة في كل مفتاح.
- يبقى تعبيران متطابقان داخل الجملة نفسها بنفس المفتاح، وهذا مقبول طالما نوعهما واحد. NodeId لكل تعبير يأتي لاحقًا إن احتيج.

## 7. التوصية

1. **البديل A ممكن تقنيًا** ونتائجه متطابقة في ما يغطيه.
2. **لا ننتقل الآن**: الانتقال يبطئ `nawa file.nw` من ملي ثوانٍ إلى أجزاء من الثانية.
3. الخطوة التالية المقترحة، بالترتيب:
   - إصلاح خطأ المفتاح برقم الجملة (صغير ومستقل).
   - توسيع الـ Module: classes ثم tuples و function values ثم `try` ثم statics و tests. معيار القبول: كل اختبارات المشروع متطابقة.
4. شروط قرار الانتقال الكامل: تغطية كاملة، وطريقة لتوزيع الواجهة native جاهزة (بدونها تبدأ من 0.3 ثانية)، ومتطلب زمن متفق عليه لبرنامج صغير ومتوسط.
5. تبقى واجهة Rust المرجع إلى ذلك الحين.
