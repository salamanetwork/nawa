# Ownership و Borrowing

[English](../en/OWNERSHIP.md) | [العربية](OWNERSHIP.md)

**الحالة (30 ديسمبر 2026):** المرحلتان 3 و 4 منفذتان: `OwnedBuffer` و `move` و `take` والتحرير التلقائي، و `View` و `MutableView` و `borrow` و borrow checker، على الـ VM والـ native. المرحلة 4 مقبولة وظيفيًا في المراجعة المستقلة. ومن المرحلة 5 منفذ الآن النقل على مسارات البرنامج وإعطاء المالك buffer جديدًا. القيود تحت **مؤقتة**. الدلالات والصيغة معتمدة من مالك اللغة.

## أربعة نماذج للذاكرة

| النموذج | الأنواع |
| --- | --- |
| Garbage Collected (الافتراضي) | `Array`، `String`، object، `Map` |
| Manual (`unsafe`، ‏native فقط) | `Pointer`، `RawPointer`، `Slice` |
| Ownership | `OwnedBuffer` |
| Borrowed | `View`، `MutableView` |

لا تحويل ضمنيًا بينها.

## ما يعمل الآن

```nawa
import Nawa.IO;
import Nawa.Types.*;

function createBuffer() as OwnedBuffer of Int32
    var data = owned Buffer of Int32(1024);   // كلها أصفار
    return move data;
end

function consume(take data as OwnedBuffer of Int32)
    echo! data.length;
end                                          // تتحرر هنا

function main()
    var buffer = createBuffer();
    buffer[0] = 7;
    var other = move buffer;                  // buffer بعدها غير صالح
    consume(move other);
    echo! Memory.owned();                     // 0
end
```

- العناصر: `Byte` و `Int8` و `Short` و `Word` و `Int32` و `UnsignedInteger32` و `Int` (64) و `UnsignedInteger64` و `Float32` و `Float` (64) و `Bool` و `Char`.
- ‏`b[i]` و `b[i] = v` و `+=` وأخواتها، و `b.length` و `b.elementSize` و `b.dataByteSize`.
- الحجم صفر صالح. حجم سالب، أو overflow، أو نفاد الذاكرة، أو تجاوز `Memory.limit`: خطأ قاتل بالسطر. كل index يُفحص.
- ‏`Memory.owned()`: عدد الـ buffers التي لم تتحرر (أداة تشخيص). عدّاد واحد **للعملية كلها**: يشمل كل الـ Tasks، وكل مداخل REPL، وكل اختبارات `nawa test` في التشغيل نفسه. العمليات المنفصلة (برنامج آخر، أو `Process.run`) لكل منها عدّادها.
- ‏`owned` و `move` و `take` كلمات سياقية: البرامج التي تستعملها أسماءً تعمل كما هي.

## التحرير

بعد كل مالك يُضاف `defer` يحرره، فيعمل على كل مخرج: نهاية البلوك، `return`، `break`، `continue`، و `throw`. ترتيب التحرير مع `defer` المبرمج: بعكس ترتيب التعريف (فالـ `defer` المكتوب بعد المورد يراه حيًا). ‏`defer` لا يقدر يرمي خطأ غير ممسوك أصلًا. المنقول لا يحرر شيئًا. قيمة `return` تُحسب قبل أي تحرير. الخطأ القاتل لا يشغّل أي `defer`: البرنامج ينتهي ونظام التشغيل يسترد الذاكرة، أما `nawa test` و REPL فيكملان، لذلك يحرر الـ VM بعد كل تنفيذ فاشل (اختبار أو مدخل) كل buffer صُنع أثناءه وما زال حيًا، ومنه المنقول قبل أن تستلمه الدالة. لا يُمس ما صُنع قبل التنفيذ. الـ Tasks لا تعيش بعد تنفيذها، فلا توجد Task حية تملك شيئًا منه. البرنامج المبني تنتهي عمليته فلا يحتاج هذا المسار.

## قواعد تمنع ضياع الملكية

- النداء الذي يُرجع buffer يُقبل في موضعين فقط: قيمة متغير جديد، أو `return` في دالة تُرجع `OwnedBuffer`. أي موضع آخر يُرفض: `return` في دالة أو method أو lambda ترجع `Any` أو `Any?` أو غيرهما، أو argument، أو عنصر collection، أو `spawn`.
- ‏`return` داخل lambda يخص الـ lambda وحدها، حتى لو كانت داخل دالة ترجع buffer.
- هوية المالك هي التعريف نفسه لا اسمه: كل تعريف (متغير، معامل، متغير حلقة، `catch`، ربط `case`، `var (a, b)`، معامل lambda) يخفي ما قبله باسمه داخل scope فقط.

## النقل على المسارات

يجوز نقل المالك داخل `if` أو `match` أو حلقة أو `try`. المترجم يتبع كل المسارات ويرفض أي استعمال قد يكون الـ buffer فيه قد ذهب:

| عند التقاء المسارات | حالة المالك | استعماله أو نقله |
| --- | --- | --- |
| لم ينقله أي مسار | live | مسموح |
| نقله كل مسار | moved | خطأ: `'b' was moved and cannot be used` |
| نقلته بعض المسارات | maybe moved | خطأ: `'b' may have been moved on the way here` |

- المسار المنتهي بـ `return` أو `throw` أو `break` أو `continue` لا يصل لما بعده.
- الحلقة: الـ buffer القادم من خارجها يجب أن يكون موجودًا عند بداية اللفة التالية. انقله فقط قبل `break` أو `return`، أو أعطِ المالك buffer جديدًا قبل نهاية اللفة.
- يمكن الوصول إلى `catch` من أي جملة في `try`، فكل ما نقله `try` قد يكون ذهب.
- جملة `match` بلا `else` تحسب "لم تنطبق أي case" مسارًا إضافيًا.

**التحرير لا يحتاج flag.** ‏`move` يُفرغ المالك القديم، وتحرير مالك فارغ لا يفعل شيئًا، فكل buffer يتحرر مرة واحدة بالضبط على كل مسار.

التحليل يعمل على شجرة البرنامج المهيكلة (لا `goto` في NAWA) بمرور واحد: الحلقة التي قد تختلف نهايتها عن بدايتها تُرفض بدل تكرار التحليل.

## إعطاء المالك buffer جديدًا

‏`b = owned Buffer of T(n);` أو `b = move c;` أو `b = make();` بنفس نوع العنصر. يُصنع الـ buffer الجديد أولًا: إن فشل ذلك يحتفظ `b` بما عنده. ثم يتحرر القديم. ويُرفض مع `const` و `let` و `immut`، وأثناء استعارة `b`، وللـ view، وداخل `defer`، ومع `b = move b`، ومع `+=` وأخواتها.

```nawa
import Nawa.IO;
import Nawa.Types.*;

function consume(take data as OwnedBuffer of Int32)
    echo! data.length;
end

function main()
    var buffer = owned Buffer of Int32(4);
    for i in 0..<3 do
        consume(move buffer);
        buffer = owned Buffer of Int32(i + 1);    // اللفة التالية تجد buffer من جديد
    end
    if buffer.length > 2 then
        consume(move buffer);
    end
    buffer = owned Buffer of Int32(8);            // صالح من جديد، سواء نُقل أو لا
    echo! buffer.length;
end
```

## المرفوض مؤقتًا

ما لا يستطيع المترجم إثباته يُرفض وقت الترجمة:

| المرفوض | متى يُفتح |
| --- | --- |
| ‏`move` لمالك يستعمله `defer` | لاحقًا |
| ‏`defer` في دالة تُرجع buffer (خطأ فيه كان سيضيّع المورد) | لاحقًا |
| ‏`requires` و `ensures` على دالة لها buffers | لاحقًا (تحتاج تصميمًا) |
| في نداء فيه `move`: أي argument آخر غير قيمة أو اسم متغير (قد يرمي خطأ بعد النقل) | لاحقًا |
| نداء فيه `move` داخل تعبير أكبر (يُكتب جملة، أو قيمة متغير جديد) | لاحقًا |
| في نداء فيه `move`: ترك معامل لقيمته الافتراضية وهي ليست قيمة ثابتة | لاحقًا |
| buffers في methods أو interfaces أو lambdas كمعاملات أو إرجاع، أو في field أو `Array` أو `Any` أو generic | لاحقًا (المتغير المحلي داخل method مسموح) |
| مالك في closure أو `spawn`، أو طباعته أو نسخه | ممنوع في V1 |
| native record كعنصر | بعد تثبيت قواعده الأربع |
| ‏`owned` في أعلى مدخل REPL | لاحقًا (داخل function يعمل) |

لحظة انتقال الملكية: عند تقييم `move x` نفسه. ولأن باقي المعاملات قيم أو أسماء، والـ defaults المتروكة ثوابت، فلا خطأ قابل للإمساك بين النقل واستلام الدالة. (فحص مدى نوع محدود مثل `Byte` خطأ قاتل، راجع "التحرير".)

## كيف نُفذت

- ‏`selfhost/Owned.nw`: pass قبل الـ type checker. يثبت القواعد على الـ AST، ويكتب class صغيرة لكل نوع عنصر، و `defer x.release();`، و `x.take()` مكان `move x`.
- ‏`src/owned.rs`: الكتلة نفسها، خارج الـ GC، يستعملها الـ VM والـ native بنفس الفحوص والرسائل.
- ‏VM: الـ handle رقم في جدول ويُفحص (module مشوه لا يصل لذاكرة غير buffer حي). native: عنوان الكتلة.
- لكل إنشاء أو نقل object صغير واحد يديره الـ GC يحمل الـ handle. الـ indexing لا يحجز شيئًا.
- صيغة الـ NIR Module لم تتغير (natives جديدة بالاسم)، فرقم نسختها كما هو.

## الأداء (baseline)

`python3 bench/newfront/owned/run.py <nawa>`، ‏Linux x86-64، ‏2 CPUs، الوسيط من 5.

| البرنامج | الوقت |
| --- | --- |
| ‏20 دورة كتابة وقراءة على مليون `Int32`: ‏`Array` | 0.19 s |
| نفسه: `Slice` يدوية | 0.12 s |
| نفسه: `OwnedBuffer` | 0.35 s |
| ‏100 ألف حجز وتحرير 256 عنصرًا: `Array` | 0.19 s |
| نفسه: `OwnedBuffer` | 0.02 s |

(الرقم اليدوي للحجز 0.01 s، والأرجح أن clang حذف الحجز، فلا يُقارن به.) الـ indexing أبطأ لأن كل وصول نداء لدالة في الـ runtime غير مدمج. التحسين: توليد load/store مباشرة في LLVM.

## الاستعارة (المرحلة 4)

```nawa fragment
borrow buffer as view            // View of Int32: قراءة، ويجوز أكثر من واحدة
    echo! view[0];
end

borrow mut buffer as view        // MutableView of Int32: حصرية
    view[0] = 100;
end

function inspect(borrow data as View of Int32)
    echo! data[0];
end
function process(borrow mut data as MutableView of Int32)
    data[0] = 100;
end

inspect(borrow buffer);
process(borrow mut buffer);
```

- الـ view تعطي `v[i]` و `v.length` و `v.elementSize` و `v.dataByteSize`، و `v[i] = x` و `+=` للـ `MutableView` فقط.
- الاستعارة تنتهي بنهاية البلوك أو النداء، بأي طريق خرج منه (`return`، `break`، `continue`، أو خطأ).
- لا تملك ولا تحرر ولا تنسخ: الـ view هي الـ buffer نفسه باسم آخر، فإنشاؤها لا يحجز شيئًا ولا يعتمد على الحجم.
- ‏`View` و `MutableView` لا يأتيان إلا من `OwnedBuffer`. لا تحويل من `Array` أو `Slice` أو `Pointer`. البرنامج الذي يعرّف نوعًا باسمه `View` يحتفظ به.

| وأثناء الاستعارة | قراءة المالك | كتابة المالك | `borrow` أخرى | `borrow mut` | `move` |
| --- | --- | --- | --- | --- | --- |
| `borrow` | نعم | لا | نعم | لا | لا |
| `borrow mut` | لا (ولا `length`) | لا | لا | لا | لا |

**المتغير والمحتوى:** `let` و `immut` يمنعان إعادة إسناد المتغير فقط، ولا يحددان تعديل محتوى الـ buffer. الذي يحدده نوع الاستعارة. لذلك `borrow mut` من مالك `let` مسموح. (والمالك لا يُعاد إسناده وهو مستعار.)

**المرفوض في V1:** view في متغير أو field أو collection أو `Any`، أو إرجاعها، أو نسخها أو طباعتها أو `for x in v`، أو التقاطها في closure، أو `spawn` لدالة تستعير، أو استعارة view (لا reborrow، فدالة معاملها view لا تمرره لغيرها ولا تنادي نفسها به)، أو معاملات `borrow` في methods و interfaces و lambdas، أو دالة تستعير ولها `requires`/`ensures`.

**كيف يُفحص:** في `Owned.nw` نفسه. هوية المالك والمستعير هي تعريفه (لا اسمه)، ولكل مالك: نوع العنصر، وعدد استعارات القراءة، وهل هو مستعار للكتابة، وحالته على المسار (live أو moved أو maybe moved). الاستعارة lexical.

**الأداء** (`python3 bench/newfront/borrow/run.py <nawa>`، ‏Linux x86-64، ‏2 CPUs، الوسيط من 5): ‏20 دورة على مليون `Int32` عبر view ‏0.29 s، ومباشرة عبر المالك 0.36 s (المدى 0.28–0.36، فالفرق داخل الضوضاء). ‏10 ملايين استعارة بمعامل: 0.04 s لـ buffer من عنصر واحد ومن مليون، صفر دورات GC. ‏clang يدمج هذا النداء، فالرقم يثبت أن التكلفة لا تتبع الحجم، لا أنه ثمن نداء.

## تشخيص وقت التشغيل

‏`nawa build --check-memory` (أو `NAWA_CHECK_MEMORY=1`، وهو يعمل مع التشغيل على الـ VM أيضًا) يفحص أثناء التشغيل ما أثبته المترجم. هو شبكة أمان تحت المترجم: المترجم الصحيح لا يسمح بحدوث هذه الأخطاء.

| ما يُبلَّغ عنه | كيف |
| --- | --- |
| ‏handle غير صالح أو قديم، واستعمال بعد التحرير (ومنه عبر view) | خانة ورقم دورة، مع سطر التحرير إن كان معروفًا |
| تحرير مرتين | الجدول نفسه |
| تحرير أثناء الاستعارة، واستعارات متعارضة | عدّاد استعارات في الكتلة، يحدّثه كود يضاف في هذا الوضع فقط |
| ‏buffers لم تتحرر | تُعدّ عند انتهاء البرنامج بنجاح (البرامج المبنية) |

الـ VM يفحص الـ handles دائمًا، ويعدّ الاستعارات في هذا الوضع فقط. البناء العادي لا يحوي شيئًا من هذا الكود. وهو منفصل عن فحوص الذاكرة اليدوية (`unsafe`). ولا يُبلَّغ عن النقل أثناء الاستعارة، فهذا يرفضه الـ pass وقت الترجمة فقط.

## تكلفة المرحلة 5

‏`python3 bench/newfront/ownership/run.py <nawa>`، ‏Linux x86-64، ‏2 CPUs، ‏clang 18، الوسيط من 3.

| البرنامج | VM | Native | ‏Native مع الفحص |
| --- | --- | --- | --- |
| ‏10 ملايين buffer يحررها مالكها | 10.55 s | 1.08 s | 4.93 s |
| نفسه، ونصفها يُنقل على فرع | 14.48 s | 1.39 s | 7.52 s |
| ‏10 ملايين buffer جديد لمالك واحد | 9.75 s | 1.13 s | 5.19 s |
| ‏40 مليون وصول مفحوص عبر استعارات | 13.19 s | 0.29 s | 0.90 s |

- أقصى ذاكرة: من 15 إلى 21 MB فيها كلها. دورات GC في الـ native: من 38 إلى 57، سببها الـ objects الصغيرة التي تحمل الـ handle (واحد لكل buffer يُصنع أو يُنقل)، ولا دورات في برنامج الوصول.
- لا توجد drop flags. الفرق في الصف الثاني هو النقل نفسه: ‏`take()` يصنع حاملًا جديدًا.
- كل وصول و `release` و `take` نداء لا يدمجه clang في الـ runtime.
- بناء كل ملف استغرق أقل من 0.3 s، مع الفحص أو بدونه.

## المخطط بعد ذلك

توليد load و store مباشرة في LLVM. الـ reborrowing و non-lexical lifetimes غير معتمدين للتنفيذ.
