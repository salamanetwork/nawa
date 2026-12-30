# Ownership و Borrowing

**الحالة (30 ديسمبر 2026):** المرحلة 3 منفذة: `OwnedBuffer` و `move` و `take` وإرجاع الملكية والتحرير التلقائي، على الـ VM والـ native. **الاستعارة لم تُنفذ** (المرحلة 4). الدلالات والصيغة معتمدة من مالك اللغة.

## أربعة نماذج للذاكرة

| النموذج | الأنواع |
| --- | --- |
| Garbage Collected (الافتراضي) | `Array`، `String`، object، `Map` |
| Manual (`unsafe`، ‏native فقط) | `Pointer`، `RawPointer`، `Slice` |
| Ownership | `OwnedBuffer` |
| Borrowed (المرحلة 4) | `View`، `MutableView` |

لا تحويل ضمنيًا بينها.

## ما يعمل الآن

```nawa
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

## المرفوض مؤقتًا

ما لا يستطيع المترجم إثباته يُرفض وقت الترجمة:

| المرفوض | متى يُفتح |
| --- | --- |
| ‏`move` لمالك معرَّف خارج البلوك الحالي (`if`، `else`، `match`، حلقة، `try`). المستثنى: `return move x;` | المرحلة 5 (drop flags) |
| إعادة إسناد المالك `b = ...` | المرحلة 5 |
| ‏`move` لمالك يستعمله `defer` | المرحلة 5 |
| ‏`defer` في دالة تُرجع buffer (خطأ فيه كان سيضيّع المورد) | المرحلة 5 |
| ‏`requires` و `ensures` على دالة لها buffers | المرحلة 5 |
| في نداء فيه `move`: أي argument آخر غير قيمة أو اسم متغير (قد يرمي خطأ بعد النقل) | المرحلة 5 |
| نداء فيه `move` داخل تعبير أكبر (يُكتب جملة، أو قيمة متغير جديد) | المرحلة 5 |
| في نداء فيه `move`: ترك معامل لقيمته الافتراضية وهي ليست قيمة ثابتة | المرحلة 5 |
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

(الرقم اليدوي للحجز 0.01 s، والأرجح أن clang حذف الحجز، فلا يُقارن به.) الـ indexing أبطأ لأن كل وصول نداء لدالة في الـ runtime غير مدمج. التحسين: توليد load/store مباشرة في LLVM. استعارة View لم تُنفذ فلا قياس لها بعد.

## المرحلة 4: الاستعارة (معتمدة، لم تُنفذ)

```nawa
borrow buffer as view            // View of Int32: قراءة، يجوز أكثر من واحدة
    echo! view[0];
end

borrow mut buffer as view        // MutableView of Int32: حصرية
    view[0] = 100;
end

function inspect(borrow data as View of Int32)
function process(borrow mut data as MutableView of Int32)
inspect(borrow buffer);
process(borrow mut buffer);
```

- ‏`View` و `MutableView` نوعان مستقلان عن `Slice`. لا تحويل من `Slice` أو `Pointer` إليهما. لا Nullable Views ولا view بلا مالك.
- لا تملك ولا تحرر، وكل وصول مفحوص الحدود، ولا تحتاج `unsafe`.
- ‏`borrow mut` يحتاج مالكًا يسمح بالتعديل. تعديل المحتوى غير إعادة إسناد المتغير.
- ‏`processTwo(borrow mut b, borrow b)` مرفوض. استعارة المعامل تنتهي بانتهاء النداء، حتى عبر exception.
- ممنوع في V1: إرجاع borrow، وتخزينه في collection أو field، وclosure، ونقل المالك أثناء استعارته، و reborrow غير مدعوم، وتمريره عبر `Any` أو `by reference` أو Raw Pointer.

## المرحلة 5 وما بعدها

الحالة لكل مالك `live` أو `moved` أو `maybe-moved` بتحليل على control-flow graph، و drop flags لما يختلف الفرعان، ثم فتح ما في جدول المرفوض. ثم المرحلة 6: اختبارات GC واليدوي والملكية معًا.
