# ‏FFI المرحلة 2: الـ exports وملفات الـ object (تصميم)

[English](../en/EXPORTS-RFC.md) | [العربية](EXPORTS-RFC.md)

**الحالة: معتمد (31 ديسمبر 2026)، ويُنفَّذ على خطوات [الخطة](EXPORTS-PLAN.md).** ما لم تُعلَّم خطوته هناك
أنها تمت، فما تصفه غير متاح بعد. القرارات في القسم 8.

## 1. الموجود اليوم

| الجزء | اليوم | معناه للـ exports |
| --- | --- | --- |
| الواجهة الأمامية | `external function` تستورد دالة C. لا visibility على المستوى الأعلى: كل اسم ظاهر | نحتاج طريقة لتعليم الدالة المصدَّرة |
| ‏LLVM IR | `selfhost/Llvm.nw` يكتب كل دالة NAWA بصفة `internal`؛ التعريف الوحيد الظاهر خارجًا هو `main` | الـ exports أغلفة (wrappers) جديدة؛ لا يظهر شيء بالصدفة |
| `main` | تنادي بدء الـ runtime، وتسجل المصادر والـ stack والـ roots والـ tasks والأصناف والأسماء والثوابت، وتشغل الـ statics وعبارات المستوى الأعلى و `main`، ثم تنتظر الـ tasks وتنهي | المكتبة تحتاج نفس التجهيز بلا `main` الخاصة بـ NAWA |
| ‏Runtime | مكتبة Rust ساكنة داخل `nawa`. الـ heap والـ tasks لكل thread؛ جداول الذاكرة والـ globals لكل process | thread مالك واحد |
| الأخطاء | الخطأ القاتل يطبع وينهي الـ process. ‏`throws` يفحصها المترجم: لا يخرج خطأ من دالة لا تعلنه | لا طريق رجوع من الأخطاء القاتلة إلى C |
| ‏Stack | الـ runtime يرفع حد stack الـ process ويحسب أرضية النداءات لـ thread البرنامج نفسه | كلاهما خطأ داخل host |
| البناء | `nawa build` يعطي الـ IR والـ runtime لـ Clang في خطوة واحدة؛ `--emit-llvm` يكتب الـ IR؛ `nawa setup` يكتب الـ runtime و `clang.args` | إخراج الـ object وضع إضافي لـ Clang |

تجربة واحدة (Linux، ‏Clang 18، برنامج من سطر واحد مبني كمكتبة مشتركة): 1976 رمزًا مصدَّرًا، منها 171 من
`nawa_rt_*` الخاصة بالـ runtime. ومع `-Wl,--exclude-libs,ALL` لا يبقى إلا `main`. إذن المكتبة المشتركة تحتاج
إخفاء الـ runtime عمدًا، وإلا قد ترتبط مكتبتا NAWA (أو مكتبة وبرنامج) كل منهما بـ runtime الأخرى. لم يُجرَّب
Windows.

## 2. الدوال المصدَّرة

### 2.1 الصياغة (تحتاج موافقة)

الموصى به، بصياغة الـ attributes الموجودة:

```text
@export
function add(a as Int32, b as Int32) as Int32
    return a + b;
end

@export("vec_length")
function length(v as Pointer of Vec) as Float
    unsafe
        return Math.sqrt(v.x * v.x + v.y * v.y);
    end
end
```

| البديل | له | عليه |
| --- | --- | --- |
| ‏A. ‏`@export` و `@export("name")` (موصى به) | بلا كلمة محجوزة جديدة؛ الكود القديم لا يتأثر | attribute يغير الناتج، بخلاف الموجود اليوم |
| ‏B. ‏`export function add(...)` و `export "name" function ...` | يُقرأ مثل `external function` | كلمة محجوزة أو سياقية جديدة |
| ‏C. قائمة تُعطى للبناء: `--export add` | لا تغيير في اللغة | المصدر لا يقول ما هو العام؛ التوقيعات تنزاح |

### 2.2 القواعد

- دالة على المستوى الأعلى فقط: لا method ولا lambda ولا `async` ولا generic، ولا defaults أو `params`.
- لا تعلن `throws`. المترجم يجبرها أصلًا على التقاط ما تناديه.
- المعاملات والنتيجة هي أنواع C في [الـ ABI](FFI-ABI.md): الأرقام، و `Bool`، والحروف، و `Pointer of T`، و
  `Pointer? of T`، و `RawPointer`، حيث `T` رقم أو `native record`؛ أو بلا نتيجة. ‏`String` و `Array` والكائنات
  والـ slices و `ForeignSlice` والـ buffers وقيم الدوال والـ tuples والـ records بالقيمة مرفوضة: لا يعبر كائن
  يديره الـ GC أبدًا.
- الـ buffer يصل مؤشرًا وطولًا، وتصنع الدالة منه `ForeignSlice`.
- معامل `Pointer` غير القابل لـ null إذا استقبل NULL فهو خطأ قاتل، يُفحص عند الدخول. استعمل `Pointer? of T`
  عندما يكون NULL argument صالحًا.
- ‏Calling convention: المعتاد لـ C على المنصة فقط. القيم الضيقة تُمدَّد كما في الاستيراد.

### 2.3 الأسماء

الرمز هو اسم الدالة، أو النص المعطى لـ `@export`. بلا mangling. يُرفض وقت الترجمة: exportان برمز واحد؛ رمز هو
أيضًا `external`؛ و `main`؛ والأسماء التي تبدأ بـ `nawa` أو `_`؛ وكلمات C و C++ المحجوزة (يجب أن يُترجم الـ
header)؛ و `<lib>_init` و `<lib>_shutdown` الخاصتان بالمكتبة. التصادم مع رموز الـ host أو مكتبات أخرى يكتشفه
الـ linker أو لا يكتشفه أحد: النصيحة prefix لكل مكتبة.

### 2.4 المؤشرات الخارجة

المؤشر المرجَع إلى C ذاكرة يدوية (`Memory.allocate`) أو ذاكرة أعطاها الـ host. لا يكون أبدًا ذاكرة كائن مُدار
أو `OwnedBuffer`. ومن يحرر جزء من عقد كل دالة: ذاكرة NAWA تحررها دالة NAWA مصدَّرة، لا `free` الخاصة بـ C. لا
يستطيع المترجم إثبات ذلك لكل مؤشر؛ يوثَّق كواجب على المبرمج، و `--check-memory` يبلغ عن التسريب عند الإغلاق.

المؤشر الداخل قد يشير إلى ذاكرة C أو يعود إلى ذاكرة NAWA. ‏`p.read()` المفحوصة تقبل ذاكرة NAWA فقط، و
`FFI.slice` تقبل الأجنبية فقط، لذلك **يجب أن تعرف الدالة أيهما تنتظر**. هذا قيد حقيقي في المرحلة 2.

## 3. ملفات الـ object

```text
nawa build lib.nw --emit-object -o lib.o          # lib.obj on Windows
nawa build lib.nw --emit-header lib.h
nawa setup runtime/                               # exists: the runtime library and clang.args
clang host.c lib.o runtime/libnawart.a ...        # the host links
```

- المترجم يكتب LLVM IR كما الآن؛ و `clang -c` يصنع ELF على Linux و COFF على Windows. ‏NAWA لا تكتب ملفات
  object ولا linker ولا back end من عندها.
- الـ object يحوي البرنامج فقط. الـ runtime يبقى مكتبة ساكنة منفصلة.
- ‏`--emit-object` تقبل ملفًا بلا `main`؛ والملف الذي فيه `main` و exports يُرفض في البداية (قاعدة واحدة، بلا
  نقطة دخول ثانية مخفية). الأوامر الحالية ومخرجاتها لا تتغير.
- ‏`nawac` تأخذ نفس الخيارات عبر نفس الـ IR.

## 4. المكتبات

| الشكل | Linux | Windows | متى |
| --- | --- | --- | --- |
| ‏Object ومكتبة runtime (ملفان) | `.o` و `.a` | `.obj` و `.lib` | أولًا |
| مكتبة مشتركة | `.so` | `.dll` و import `.lib` | ثانيًا |
| مكتبة ساكنة واحدة مدمجة | `.a` | `.lib` | لاحقًا: تحتاج `llvm-ar` أو `lib.exe`، أي أداة مطلوبة جديدة |

- المشتركة: لا يظهر إلا دوال `@export` و init و shutdown (version script على Linux، وقائمة `.def` أو
  `dllexport` على Windows). كل ما عداها، ومنه الـ runtime، مخفي. واختبار يسرد الرموز.
- يجب أن يكون الـ runtime ‏position independent. نجح في تجربة Linux؛ و Windows يحتاج تحققًا.
- الـ header: ‏`#include <stdint.h>` و `<stdbool.h>` و `<uchar.h>`؛ كل `native record` مستعمل بحقوله بترتيب
  التصريح، مع `_Static_assert` على الحجم؛ والـ prototypes؛ وحارس `extern "C"`؛ وتعليقات تقول أي المؤشرات قد تكون
  NULL. يُولَّد من نفس التوقيعات المفحوصة التي تُولَّد منها الأغلفة.
- ‏`--link` تعمل كما هي. وعلى الـ host أن يربط أيضًا مكتبات النظام في `clang.args`.

## 5. البدء والإنهاء

### 5.1 الواجهة (تحتاج موافقة)

```c
/* 0: ready. 1: was already ready. Negative: cannot start (shut down before, or another thread owns it) */
int32_t mylib_init(void);
/* 0: done. Negative: not initialized, wrong thread, or called from inside the library */
int32_t mylib_shutdown(void);
```

الـ prefix هو اسم المكتبة (`--library-name`، وافتراضيًا اسم الملف). اسم عام مثل `nawa_init` يتصادم بين مكتبتين.

### 5.2 القواعد

| السؤال | جواب المرحلة 2 | عند المخالفة |
| --- | --- | --- |
| الاستعمال قبل `init` | غير مسموح | قاتل، مع اسم الـ export |
| ‏`init` مرتين | ترجع 1 ولا تفعل شيئًا؛ بلا عدّ | |
| ‏`shutdown` مرتين، أو `init` بعد `shutdown` | غير مدعوم | نتيجة سالبة؛ ونداء export بعدها قاتل |
| ‏Threads | الـ thread الذي نادى `init` يملك المكتبة | export من thread آخر: قاتل؛ ‏`init` و `shutdown`: سالب |
| ‏Reentrancy (‏export تنادي C التي تنادي export) | غير مدعوم | قاتل |
| عدة مكتبات NAWA في process واحدة | غير مدعوم ولم يُختبر. ‏runtimeان ساكنان لا يرتبطان | |
| التفريغ (`dlclose` و `FreeLibrary`) | غير مدعوم: حالة الـ thread و stacks الـ tasks تبقى. ‏Linux: ربط `nodelete`؛ ‏Windows: الـ module يثبت نفسه | |
| ‏`fork` بعد `init` | غير مدعوم | غير معرف |

### 5.3 ما تفعله `init` وكل نداء

- ‏`init` تفعل ما تفعله `main` قبل البرنامج: المصادر والأسماء والأصناف والثوابت والـ roots والـ tasks؛ ثم الـ
  statics وعبارات المستوى الأعلى، مرة واحدة. **لا** تغير حد stack الـ process ولا تثبت signal handlers. تقرأ
  الحدود الحقيقية لـ thread المنادي (`pthread_getattr_np` و `GetCurrentThreadStackLimits`) لفحوص الـ 10,000
  نداء والـ stack. العبارة التي تفشل قاتلة.
- كل export غلاف: يفحص الحالة والـ thread والـ reentrancy؛ يصفر عمق النداءات؛ ينادي الدالة؛ يشغل الـ tasks
  المنتظرة إلى نهايتها؛ يفرغ مخرجات NAWA؛ يرجع.
- الـ roots: الـ statics وحدها تعيش بين النداءات. لا يُعطى شيء مُدار للخارج، فلا يحمل الـ host أي root.
- الـ tasks: ‏`spawn` يعمل داخل النداء، وكل task تنتهي قبل رجوعه. ‏task لا تنتهي تمنع النداء من الرجوع. لا تعمل
  task بين النداءات، ولا ينطلق timer ولا event وقتها.
- ‏`shutdown` لا تنتظر جديدًا، تفرغ المخرجات، تبلغ عن التسريب في البناء المفحوص، وتعلّم المكتبة ميتة. **لا تحرر
  الـ heap المُدار** في النسخة الأولى؛ نظام التشغيل يحرره عند خروج الـ process. تحريره يحتاج teardown للـ runtime
  غير موجود.

## 6. الأخطاء عند الحدود

لا يعبر خطأ NAWA ولا unwinding إلى C: الـ exports لا تستطيع إعلان `throws`، وإن وصل خطأ إلى غلاف مع ذلك فهو عيب
في المترجم وقاتل. ‏C++ exception أو `longjmp` عبر frames الخاصة بـ NAWA يظل غير معرف.

الإخفاقات القابلة للمعالجة نتائج عادية: الدالة تلتقط وترجع كودًا، أو تملأ `native record` معطى بمؤشر. لا تُضاف
قناة أخطاء ضمنية.

**الأخطاء القاتلة (تحتاج قرارًا):** فهرس خارج الحدود، و overflow، و `assert` فاشل، وحد الذاكرة، وما شابه.

| الخيار | أثره |
| --- | --- |
| ‏A. إنهاء process الـ host (موصى به للمرحلة 2) | ما يحدث اليوم؛ بسيط وصادق؛ **المكتبة تستطيع قتل الـ host**، ويجب ذكر ذلك في الـ header والوثائق |
| ‏B. الرجوع إلى الـ host بـ `setjmp`/`longjmp` | يتخطى `defer` ويترك الـ locks وحالة الـ runtime مكسورة. مرفوض |
| ‏C. ‏Unwinding إلى الغلاف ثم status code | صحيح، لكنه يحتاج تنظيفًا عند الـ unwinding في المترجم والـ runtime كله: milestone مستقلة |
| ‏D. دالة من الـ host تُنادى قبل الإنهاء | تحتاج callbacks، وهي غير معتمدة |

`Env.exit` في المكتبة تُرفض وقت الترجمة (تحتاج موافقة).

## 7. الأمان والتوافق

- البرامج التي لا تصدّر تُبنى كما اليوم؛ و `@export` في `nawa build` عادي أو على الـ VM تُرفض ولا تُتجاهل.
- ‏C تستطيع كسر كل ضمانة: طول خاطئ، أو مؤشر محرر، أو thread خاطئ داخل نداء. ‏NAWA تفحص ما تراه، والمذكور أعلاه.
- ‏`NAWA_MAX_MEMORY` و `Memory.limit` يعدّان ذاكرة NAWA فقط، لا ذاكرة الـ host.
- مخرجات NAWA و `stdout` الخاصة بـ C لكل منهما buffer منفصل.
- الترخيص لا يتغير: MIT OR Apache-2.0. استثناء ربط الـ runtime المعلّق يصبح أهم عندما يشحن آخرون مكتبات فيها
  الـ runtime ‏([RFC](RUNTIME-EXCEPTION-RFC.md)).

## 8. القرارات

اتُّخذت في المراجعة المعمارية التي أذنت بالمرحلة 2. حيثما يقول النص أعلاه «موصى به» أو «يحتاج موافقة»،
فهذا القسم هو الحسم.

1. الصياغة: ‏`@export` و `@export("c_name")`. لا يظهر للخارج إلا الدوال العليا المعلَّمة.
2. الأخطاء القاتلة تنهي عملية الـ host. مقبول لهذا الـ ABI التجريبي، **وليس كإجابة نهائية**: يجب أن يقوله
   الـ header والوثائق صراحة، ولا يتحول خطأ قاتل إلى `0` أو `NULL`. لا `setjmp`/`longjmp`. الاسترداد
   [milestone مستقلة](ROADMAP.md) وليست جزءًا من المرحلة 2.
3. ‏`init` و `shutdown` صريحتان. thread مالك واحد ومكتبة NAWA واحدة في العملية. لا reentrancy، ولا `init`
   ثانية، ولا تفريغ.
4. التوقيعات غير المدعومة تُرفض؛ وكذلك `main` مع الـ exports، و `Env.exit` في المكتبة.
5. ملف object و header أولًا، ثم `.so` و DLL. المكتبة الثابتة المدمجة تبقى مؤجلة.
6. ‏NIR تبقى الإصدار 5. المكتبة المربوطة مع runtime لم تُصنع له يجب أن يفشل ربطها؛ وإصدار NIR وحده لا
   يقول ذلك.
