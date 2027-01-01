# تسليم المكتبة القياسية

[English](../en/STDLIB-HANDOFF.md) | [العربية](STDLIB-HANDOFF.md)

للعمل على موديولات المكتبة القياسية قبل أن تصبح رسمية. يصف مترجم الـ commit المذكور في
`BUILD-INFO.txt`، ولا شيء هنا إصدار مستقر.

## تثبيت أداة الترجمة

يبني مسار العمل `Dist` في المستودع الملفين `nawa-linux-x64.tar.gz` و `nawa-windows-x64.zip` لكل
commit مدفوع، باستخدام LLVM 23، ويجربهما على أجهزة بلا Rust. خذ الناتج الخاص بالـ commit الذي
تثبته بالضبط (GitHub Actions، مسار `Dist`، وتنتهي صلاحية النواتج حسب إعداد الاحتفاظ في المستودع).
يسجل `BUILD-INFO.txt` الـ commit والمترجم وهوية ABI الـ runtime وإصدار NIR module، ويتحقق
`SHA256SUMS` من الملفات. يجب أن تأتي `nawa` و `nawa-front` و `lib/Nawa` من الأرشيف نفسه.

```text
sha256sum -c SHA256SUMS
cat BUILD-INFO.txt
./nawa --module-path /path/to/nawa-stdlib/lib program.nw
NAWA_CLANG=clang-23 ./nawa build --module-path /path/to/nawa-stdlib/lib program.nw -o program
```

تشغيل البرنامج لا يحتاج Rust ولا LLVM. أما `build` فيحتاج clang، وقد جُربت الأرشيفات مع LLVM 23.
وتستخدم اختبارات CI أيضًا clang الموجود في صورة الجهاز.

## استيراد الموديولات التجريبية

انظر [الموديولات التجريبية](MODULE-PATH.md). كل المكتبات العشرين في فرع `stdlib/incubation`
‏(commit ‏`b464871`) تُحل عبر `--module-path`. وتحمل `Decimal` و `Json` و `Path` و `Random` و
`Text` أسماء موديولات رسمية، فتُستخدم الرسمية وتظهر ملاحظة بذلك. هذه المرشحات الخمسة تحتاج اسمًا
آخر أو دمجًا مُراجعًا في الموديول الرسمي. كان هذا فحصًا للاستيراد والترجمة، وليس تشغيلًا
لاختباراتها.

## الـ generics والـ callbacks اليوم

```text
Box of Int                      // classes: one copy per type argument
function first of T(xs as Array of T) as T
first of Int([1, 2])            // or first([1, 2]) when inference can decide
type Step = function(Int) as Int;
```

الـ callbacks: ما يعمل وما لا يعمل في جدول [الـ callbacks](CALLBACKS.md).

## قيود يجب التخطيط حولها

لا يمكن استدعاء الأعضاء الساكنة لـ class عام، و `private` خاص بكل instantiation، ولا يوجد تحميل
زائد للمعاملات أو للـ constructors، ولا الصيغة العلمية للأعداد، ولا `==` بنيوي على المجموعات. كل
منها في [جدول الملاحظات](STDLIB-ISSUES.md) مع المرحلة المخططة له.

## الاختبار

اختبر كل موديول على الـ VM ومبنيًا، ومع `NAWA_GC_STRESS=1`:

```text
nawa --module-path lib test tests/X.nw
nawa build --module-path lib tests/run_X.nw -o x && NAWA_GC_STRESS=1 ./x
```
