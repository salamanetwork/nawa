# FFI المرحلة 3: الـ callbacks الأصلية

[English](../en/FFI-CALLBACKS-RFC.md) | [العربية](FFI-CALLBACKS-RFC.md)

الحالة: **اعتُمدت في 1 يناير 2027 ونُفِّذت** للـ callbacks المتزامنة على الـ thread نفسه (النوع A أدناه).
أما الـ callbacks المحتفظ بها وغير المتزامنة والقادمة من thread أجنبي فـ**لم تُنفَّذ** وتحتاج تصميم دورة
حياة خاصًا بها. كل هذا للبرامج المبنية (`nawa build`) فقط. الاختبارات في `tests/foreign_callbacks.rs`
مع ملفات C و C++ في `tests/native/callbacks`.

## 1. أنواع الـ callbacks

| النوع | متى يستدعيها C | الحالة |
| --- | --- | --- |
| A. متزامنة | أثناء الاستدعاء الخارجي فقط، على الـ thread نفسه | منفَّذة |
| B. محتفَظ بها | يحتفظ C بالمؤشر | غير منفَّذة |
| C. بعد الرجوع | أثناء استدعاء خارجي لاحق على الـ thread نفسه | غير منفَّذة |
| D. thread أجنبي | من thread آخر في نظام التشغيل | غير مدعومة، وتُكتشف |

## 2. طريقة الكتابة

callback لها context: يمرر المستدعي أي قيمة دالة في Nawa، ويمكنها التقاط المتغيرات.

```text
external function sort_with(items as Pointer of Int32, count as UnsignedInteger64,
    compare as external function(Pointer of Int32, Pointer of Int32, context) as Int32,
    data as context);

unsafe
    sort_with(items.pointer(), 6, function(a, b) as Int32
        return Int32(Int(a.read()) - Int(b.read()));
    end);
end
```

- `external function(...) as T` هو نوع مؤشر دالة في C.
- `context` كلمة لها معنى هنا فقط. داخل النوع تحدد موضع تمرير C لـ `void*`، وعلى parameter في الدالة
  الخارجية تحدد أي argument يحملها. والمستدعي لا يكتب ذلك الـ argument.
- parameter واحد من نوع `context` يخدم كل الـ callbacks التي لها context. وعند وجود أكثر من واحد يذكر
  كل منها ما يخدمه: `one as context of a, two as context of b`.
- يمكن أن يأتي `context` في أي موضع في القائمتين.
- callback قد تغيب: `type Step = external function(context) as Int;` ثم `Step?`. يمكن للمستدعي تمرير
  `null` فيحصل C على NULL.

callback بلا context: دالة عليا فقط مذكورة باسمها في الاستدعاء، أو `null`.

```text
external function apply(f as external function(Int) as Int, value as Int) as Int;

unsafe
    echo! apply(square, 12);
end
```

مؤشر الدالة القادم من C (نتيجة، أو parameter في export) قيمة من هذا النوع. يُستدعى بـ `call` داخل
`unsafe`، والـ context إن وُجد في النوع هو `RawPointer?`:

```text
type Adder = external function(Int, context) as Int;
external function give_adder() as Adder;

unsafe
    var add = give_adder();
    echo! add.call(5, data);
end
```

## 3. الأنواع

المعاملات والنتيجة: الأعداد و `Bool` والمحارف و `Pointer` و `Pointer?` و `RawPointer` (انظر
[FFI-ABI](FFI-ABI.md)). لا `String` ولا `Array` ولا كائنات ولا record بالقيمة ولا buffer مملوك ولا view.
يجب أن تطابق الدالة الممررة تمامًا، و `throws` مرفوض. اتفاقية الاستدعاء هي اتفاقية المنصة.

## 4. كيف تعمل

- يكتب `nawa build` دالة C ساكنة واحدة لكل callback. لا يُولَّد أي كود أثناء تشغيل البرنامج.
- للـ callback التي لها context توضع قيمة الدالة في جدول داخل الـ runtime طوال الاستدعاء الخارجي.
  يحصل C على **رقم** في الـ `void*` وليس عنوانًا، ولا يُستخدم رقم مرتين.
- عندما يستدعي C يُفحص الرقم والـ thread قبل لمس أي ذاكرة لـ Nawa. والاستدعاء بعد رجوع الاستدعاء
  الخارجي، أو من thread آخر، أو بـ context آخر ينهي العملية برسالة.
- تبقى قيمة الدالة جذرًا للـ collector في إطار المستدعي. والاستدعاءات تتداخل.

## 5. القواعد

- **لا يجوز للـ callback الانتظار ولا النوم ولا تبديل المهام.** يرفض المترجم `Time.sleep` و
  `Scheduler.pause` و `wait` و `send` و `receive` المكتوبة داخل callback (الثلاثة الأخيرة فقط عندما لا
  يملك أي class في البرنامج method بالاسم نفسه). والانتظار الذي يُبلَغ عبر استدعاءات أخرى يوقَف وقت
  حدوثه مع سلسلة الاستدعاءات. هذه القاعدة للـ callbacks الأصلية فقط.
- لا يدخل أي خطأ من Nawa إلى C. الخطأ القاتل داخل callback ينهي العملية دون فك إطارات C. ومرور
  استثناء C++ أو `longjmp` عبر callback سلوك غير معرّف.
- **الـ callback بلا context لا يمكن كشف استدعائها المتأخر.** يُفحص الـ thread فقط. يجب ألا يستدعيها C
  إلا أثناء الاستدعاء الخارجي الذي استلمها.
- ما يمرره C صالح فقط للمدة التي يحددها C. ومع `--check-memory` تُرفض `read` على مؤشر إلى ذاكرة يملكها
  C كما في أي موضع: استخدم `FFI.slice`.
- استدعاء مؤشر دالة C بتصريح خاطئ سلوك غير معرّف.

## 6. ما لم يتغير

صيغة NIR module باقية على الإصدار 5: مؤشر الدالة record يحمل عنوانًا مثل `Pointer`. والـ VM والـ REPL
والواجهة القديمة ترفض هذه الصياغة.

## 7. ما لم يُنجز

- الـ callbacks المحتفظ بها (`ForeignCallback` مملوك يُغلق بعد أن ينساه C)، وغير المتزامنة، وقادمة من
  thread أجنبي.
- تخزين مؤشر دالة في متغير أو record من اسم دالة Nawa: لا يُقرأ الاسم بهذه الطريقة إلا كـ argument
  لدالة خارجية.
- parameter في callback يكون هو نفسه مؤشر دالة.

كان المقترح الأول يكتب استدعاء مؤشر C بصيغة `f(x)`، وصارت `f.call(x)` حتى يظهر الاستدعاء إلى C في
موضعه.
