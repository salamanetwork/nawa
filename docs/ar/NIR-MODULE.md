# صيغة ملف NIR Module

[English](../en/NIR-MODULE.md) | [العربية](NIR-MODULE.md)

**النسخة الحالية: 5.** الكود: `selfhost/ModuleWriter.nw` (الكاتب) و `src/module.rs` (القارئ والفاحص والـ bytecode).

## الغرض

الملف الذي ينقل البرنامج المترجم من الواجهة المكتوبة بـ NAWA إلى الـ VM المكتوبة بـ Rust. ‏`nawa file.nw` يستعمله داخليًا، و `nawa run-module` (تجريبي) يشغّل ملفًا محفوظًا.

```
file.nw ──► NAWA front end (loader → checker → NIR) ──► file.nwm ──► Rust: read → check → bytecode → VM
```

```
nawa selfhost/module.nw lib/Nawa app.nw app.nwm
nawa run-module app.nwm
nawa selfhost/module.nw lib/Nawa app.nw tests.nwm test
nawa run-module --test tests.nwm
```

## التاريخ

| النسخة | ما أضافته |
| --- | --- |
| 1 | الدوال والـ registers والـ blocks والتعليمات |
| 2 | classes و records و interfaces و invariants |
| 3 | نقطة البداية `@script`، وهو اسم لا يقدر برنامج على كتابته |
| 4 | أسطر `mark` التي يستعملها الـ REPL |
| 5 | `newpacked`: مصفوفات عنصرها نوع محدد الحجم |

القارئ يقبل **نسخته فقط**، فلا توافق للأمام ولا للخلف. ابنِ `nawa` و `nawa-front` من نفس المصادر.

## البنية

نص UTF-8، عنصر في كل سطر، والحقول مفصولة بـ tab. الأسماء تُعلن قبل استعمالها.

```
nawa-module   5
file          path/to/main.nw
iface         Name
class         Name      Parent|-     true|false (record)
static        Name      type
in            ClassName
field         ...
method        FunctionName|-
meets         InterfaceName
invariant     FunctionName
function      name      params       returns     ...
shown         name used in stack traces
regs          type      type         ...
local         name      type
block
i             line      target|-     operation   arguments...
end           line      kind         arguments...
mark          block     name
test          start-function         name
end-module    number-of-functions
```

دالة البداية `@script` لا تأخذ ولا ترجع شيئًا. تُكتب فقط الدوال والـ classes التي يصل إليها البرنامج.

## الأنواع

‏`i64` و `u64` و `f64` و `f32` و `bool` و `char` و `dec` و `str` و `void` و `any`، والـ objects والـ interfaces بالاسم، والمركبة `array` و `map` و `tuple` و `fn` و `opt`، كما في [NIR](NIR.md). أنواع الـ tuple والدالة محدودة بـ 256 جزءًا.

## التعليمات

| المجموعة | العمليات |
| --- | --- |
| القيم والمحليات | `const` `load` `store` `clear` `loadstatic` `storestatic` |
| الحساب | `binary` (‏`add sub mul div rem pow bitand bitor bitxor shl shr eq ne lt le gt ge`)، و `unary` (‏`neg not bitnot`)، و `convert` `astext` `concat` `fit` |
| المجموعات | `newlist` `newarray` `newpacked` `newtuple` `tupleget` `newmap` `index` `setindex` `slice` `length` |
| الكائنات | `new` `getfield` `setfield` `isa` `wrap` `unwrap` `nothing` `checkinvariant` |
| النداءات | `call` `closure` `callvalue` `virtual` `interface` `native` |
| الفحوص | `check` (‏`require ensure invariant assert step`)، و `checkequal` |
| الأخطاء | `caught` `holdtrace` `restoretrace` |

نهايات الـ block: ‏`jump` و `branch` و `ret` و `missingreturn` و `throw` و `rethrow` و `invoke` (نداء بمخرج عادي ومخرج خطأ).

**مراجع الـ native:** ‏`native` تسمي دالة في الـ runtime. ‏`src/natives.rs` فيه توقيع كل واحدة والفاحص يقارن. دوال `Tasks` تحتاج function values وتُفحص معها.

## القراءة في ثلاث خطوات

لكل خطوة نوع في Rust فلا يمكن تخطي واحدة.

| الخطوة | ما تضمنه |
| --- | --- |
| `read` → `Unchecked` | الأسطر صحيحة الشكل، والأحجام داخل الحدود |
| `check` → `Checked` | الأنواع والـ registers والنداءات وشجرة الـ classes وتواقيع الـ natives متفقة |
| `bytecode` | ما تشغله الـ VM |

الملف **المشوه** يُرفض برسالة `module line N: ...` أو `the module is not valid: ...`، ولا يجوز أبدًا أن يسبب panic للقارئ.

## حدود الموارد

| الحد | القيمة |
| --- | --- |
| حجم الملف | 64 MiB |
| ملفات المصدر | 10,000 |
| الدوال | 50,000 |
| الـ registers (والمحليات) للدالة | 100,000 |
| الـ blocks للدالة | 50,000 |
| التعليمات في الملف | 2,000,000 |
| مجموع blocks × (registers + locals) | 200,000,000 |
| أجزاء tuple أو معاملات | 256 |
| classes و interfaces و statics | 2,000 لكل منها |
| أعضاء class واحدة | 1,000 |
| ملف مصدر يُقتبس منه في خطأ | 16 MiB |

## مسارات المصدر والتشخيص

الملف يسمي ملفات المصدر وقد يأتي من أي مكان. **الافتراضي: لا يُقرأ أي ملف**، ويعرض الخطأ الملف والسطر فقط. ‏`nawa run-module --sources <فولدر>` (يمكن تكرارها) تسمح بالاقتباس. يُقرأ فقط ملف `.nw` عادي حتى 16 MiB، مساره داخل الفولدر كما كُتب (يُفحص قبل لمس نظام الملفات) وبعد تتبع الـ symbolic links. أسماء الملفات والدوال لا تقبل حروف تحكم.

## الحتمية والـ bootstrap

نفس المصادر ونفس مسارات المكتبة تعطي ملفًا متطابقًا byte-for-byte. والواجهة المكتوبة كـ module تكتب نفسها جيلًا بعد جيل متطابقة (`tests/bootstrap.rs`). مسارات المكتبة تُخزن كما أُعطيت، فالتطابق مشروط بها.

## الأمان

**الملف المقبول سليم الشكل، لكنه ليس داخل sandbox وليس آمنًا للتشغيل من مصدر غير موثوق.** يقدر على كل ما يقدر عليه برنامج NAWA: قراءة وكتابة الملفات، وتشغيل برامج، والدوران بلا نهاية، واستهلاك الذاكرة. الفاحص لا يتحقق من أنواع وسائط نداء الـ interface، ولا من أن `unwrap` سبقه `is`، فتعطي الـ VM خطأ بدلًا من ذلك. اختبار آلاف الملفات التالفة لم يجد panic، وهذا مشجع وليس ضمانًا.
