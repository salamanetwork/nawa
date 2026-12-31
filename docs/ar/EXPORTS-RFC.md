# مكتبات لـ C: ‏exports وملفات object ومكتبات مشتركة

[English](../en/EXPORTS-RFC.md) | [العربية](EXPORTS-RFC.md)

**الحالة: مُنفَّذ (‏FFI المرحلة 2، 31 ديسمبر 2026)، تجريبي، وينتظر المراجعة المستقلة.** برنامج C يقدر ينادي
دوال NAWA. الأنواع هي أنواع [الـ C ABI](FFI-ABI.md). مكتبة و host كاملان يعملان على Linux و Windows في
[examples/clibrary](../../examples/clibrary/README.ar.md).

> **خطأ NAWA القاتل ينهي عملية الـ host كلها**: فهرس خارج الحدود، أو overflow، أو `assert` فاشل، أو حد
> الذاكرة، أو stack overflow، أو استخدام خاطئ للمكتبة. لا يتحول خطأ قاتل إلى `0` أو `NULL`. هذا مقبول للـ ABI
> التجريبي وليس الإجابة النهائية؛ راجع milestone «أخطاء المكتبات القابلة للاسترداد وتفكيك الـ runtime» في
> [خارطة الطريق](ROADMAP.md).

## 1. الـ export

```text
@export
function add(a as Int32, b as Int32) as Int32
    return a + b;
end

@export("vec_length")
function length(v as Pointer of Vec) as Float
    unsafe
        var one = v.read();
        return Math.sqrt(one.x * one.x + one.y * one.y);
    end
end
```

لا ينادي C إلا الدالة المعلَّمة بـ `@export`. كل دالة أخرى تبقى داخلية.

| المسموح | المرفوض، برسالة |
| --- | --- |
| الدوال العليا | الـ methods و lambdas والدوال الـ generic |
| المعاملات: الأرقام و `Bool` والحروف و `Pointer of T` و `Pointer? of T` و `RawPointer` (‏`T`: رقم أو مؤشر أو `native record`) | `String` و `Array` والكائنات والـ slices و `ForeignSlice` والـ buffers والـ tuples والـ records بالقيمة وقيم الدوال و `Int?` |
| النتيجة: واحد من هذه، أو لا شيء | `throws` و `take` و `ref` و `borrow` والقيم الافتراضية و `params` |

الرمز هو اسم الدالة، أو نص `@export("...")`. ويجب أن يكون اسم C (حروف ASCII وأرقام و `_`). المرفوض:
‏export بنفس الرمز مرتين؛ ورمز `external function`؛ و `<lib>_init` و `<lib>_shutdown`؛ والأسماء التالية.

| المرفوض رمزًا أو اسمَ record أو حقلًا | السبب |
| --- | --- |
| ما يبدأ بـ `_` أو `nawa` | محجوز للـ runtime |
| ما يحتوي `__` | محجوز في C++ |
| كلمات C و C++ المحجوزة، وما تعرّفه ملفات الـ include في الـ header، و `linux` و `unix` | لن يُترجم الـ header |
| ‏macros ملف `<stdint.h>` (‏`INT32_MAX` و `UINT64_C` و `SIZE_MAX` وغيرها) | لن يُترجم الـ header |
| للرموز والـ records فقط: دوال مكتبة ISO C (‏`strcpy` و `printf` وغيرهما)، وكل اسم يستورده الـ runtime أو يعرّفه (‏`read` و `write` و `socket` وغيرها)، و `pthread_*` | ستُنادى بدل الدالة الحقيقية |
| للحقول فقط: اسم record موجود في الـ header | لن يكون الـ header صالحًا في C++ |

لا يُغيَّر اسم الرمز تلقائيًا أبدًا: اختر غيره بـ `@export("...")`. أما اسم **المعامل** فهو للتوضيح فقط، لذلك
يُكتب الاسم الذي لا تقبله C (كلمة مرفوضة، أو اسم record في الـ header، أو ما ليس اسم C) على صورة `argumentN`،
حيث `N` موضعه بدءًا من 0، مع إضافة `_` حتى لا يطابق معاملًا أو record آخر. التعارض مع مكتبة أخرى عند الـ host
يكتشفه الـ linker أو لا يُكتشف: أعط كل مكتبة prefix.

المكتبة فيها export واحد على الأقل، وبلا `main`، وبلا `Env.exit` يصل إليها أي كود فيها. ‏`@export` في
`nawa build` العادي أو على الـ VM أو في الـ REPL أو في `nawa test` خطأ، ولا يُتجاهل. المكتبات يبنيها الـ
front end المكتوب بـ NAWA؛ والـ legacy يرفض الـ attribute.

## 2. البناء

```text
nawa build lib.nw --emit-object [-o lib.o] [--emit-header lib.h]
nawa build lib.nw --shared [-o liblib.so] [--emit-header lib.h] [--link <library>]
nawa build lib.nw --emit-header lib.h
    [--library-name <name>] [--no-source] [--check-memory]
```

| الخيار | ينتج | الاسم الافتراضي |
| --- | --- | --- |
| `--emit-object` | ‏object ‏ELF (‏Linux) أو COFF (‏Windows)، بلا الـ runtime | `<file>.o` و `<file>.obj` |
| `--shared` | ‏`.so`، أو `.dll` مع الـ import `.lib`، والـ runtime داخلها | `lib<name>.so` و `<name>.dll` |
| `--emit-header` وحده | الـ header فقط، بلا object ولا برنامج | كما تكتبه |

`--library-name` يحدد prefix الـ `init` و `shutdown` (الافتراضي: اسم الملف). الـ header والـ object يأتيان من
نفس التعريفات المفحوصة حين يُطلبان في أمر واحد. ‏`nawac` يقبل نفس الخيارات بعد `nawa setup`. المرفوض:
`--emit-object` مع `--shared`؛ و `--link` بلا `--shared`؛ و `--emit-llvm` مع أي منها؛ و `-o` مع header وحده؛
ومخرج يكتب فوق ملف المصدر.

### ربط host مع الـ object

```sh
nawa setup runtime
clang host.c lib.o runtime/libnawart.a $(cat runtime/host.args) -o host        # Linux
```

```powershell
clang host.c lib.obj runtime\nawart.lib @(Get-Content runtime\host.args) -o host.exe   # Windows
```

يكتب `nawa setup` ملفَّي arguments، بواقع argument في كل سطر. **يستخدم الـ C host الملف `host.args`**، وفيه
مكتبات النظام التي يحتاجها الـ runtime (وعلى Windows صيغة مكتبة C أيضًا). أما `clang.args` فلربط برنامج NAWA
(‏`nawac`)، ويحدد كذلك stack ذلك البرنامج بـ 64 ‏MB على Windows، وهذا لا يخص الـ host. ومكتبات
`external function` يربطها الـ host أيضًا.

**يجب أن يكون الـ runtime هو runtime نفس الـ compiler الذي صنع الـ object.** يذكر الـ object رمزًا
`nawa_rt_abi_<hash>`، والـ hash من مصادر الـ runtime والإصدار. مع أي runtime آخر يفشل الربط لأن الرمز غير
معرَّف، بدل أن يُربط ويُفسد الذاكرة.

### المكتبات المشتركة

لا يظهر منها إلا الـ exports و `<lib>_init` و `<lib>_shutdown`؛ والـ runtime مخفي داخلها. كل ما تناديه
المكتبة يجب أن يوجد وقت ربطها: أعطِ مكتبات الـ `external function` بـ `--link`. المكتبة المشتركة لا تقدر
تنادي دالة موجودة في برنامج الـ host فقط.

## 3. واجهة C

```c
int32_t mylib_init(void);
int32_t mylib_shutdown(void);
```

| الكود | الاسم | المعنى |
| --- | --- | --- |
| 0 | `NAWA_OK` | تم |
| 1 | `NAWA_ALREADY_INITIALIZED` | ‏`init` مرة ثانية على الـ thread المالك: لم يحدث شيء |
| -1 | `NAWA_NOT_INITIALIZED` | ‏`shutdown` قبل `init` |
| -2 | `NAWA_WRONG_THREAD` | ‏thread آخر يملك المكتبة |
| -3 | `NAWA_REENTRANT` | نداء أثناء بدء المكتبة أو تنفيذ نداء أو الإغلاق |
| -4 | `NAWA_SHUT_DOWN` | أُغلقت المكتبة؛ ولا تبدأ من جديد |
| -5 | `NAWA_NO_STACK` | الباقي من stack هذا الـ thread قليل؛ لم يُحجز شيء، ويمكن لـ thread آخر المحاولة |

الحالات: غير مهيأة، وتتهيأ، وجاهزة، ونشطة (داخل export)، وتُغلق، ومغلقة. الحالة والمالك يتغيران في خطوة
ذرية واحدة، فلو نادى thread-ان `init` معًا يحصل واحد فقط على `NAWA_OK`.

| السؤال | الإجابة |
| --- | --- |
| الـ threads | الـ thread الذي نادى `init` يملك المكتبة. لو انتهى فلا يأخذ مكانه thread آخر، حتى لو أعطاه النظام نفس المعرّف |
| ‏export قبل `init`، أو بعد `shutdown`، أو من thread آخر، أو من داخل نداء | قاتل: التوقيع لا مكان فيه لكود |
| أكثر من مكتبة NAWA في العملية | غير مدعوم. ‏runtime-ان ثابتان لا يُربطان |
| التفريغ (`dlclose` و `FreeLibrary`) | غير مدعوم. المكتبة المشتركة تبقى محمَّلة (`-z nodelete`؛ وعلى Windows تثبّت نفسها). ‏object مربوط داخل مكتبة مشتركة خاصة بالـ host لا يأخذ هذه الحماية على Linux: اربط تلك المكتبة بـ `-Wl,-z,nodelete` |
| ‏`fork` بعد `init` | غير مدعوم |

**`init`** تجهّز الـ runtime ثم تشغّل الحقول الـ static وأوامر الملف العليا، مرة واحدة. والـ tasks التي تبدؤها
تنتهي قبل أن ترجع. ولا تغيّر حد stack العملية ولا الـ signal handlers.

**الـ stack.** تعمل NAWA على stack الـ thread الخاص بالـ host وتقرأ حدوده الحقيقية. تحتفظ بربع الـ stack
الصغير (بحد أقصى 1 ‏MB) للـ runtime، وتبلّغ «stack overflow» عند السطر. في الإعداد المختبَر (‏x86-64 على
Linux و Windows) احتاج الـ thread نحو 96 ‏KB من الـ stack؛ وهذه ملاحظة وليست ضمانًا. والـ recursion العميق
يحتاج thread أكبر.

**كل نداء** يفحص الحالة والـ thread، ويفحص NULL لكل مؤشر غير nullable ومدى `WideCharacter` و `Char`،
ويشغّل الدالة، وينهي الـ tasks، ويفرغ output ‏NAWA، ثم يرجع. ‏task لا تنتهي تمنع النداء من الرجوع. ولا تعمل
أي task بين النداءات.

**`shutdown`** تفرغ الـ output، وتبلّغ عن الـ leaks في بناء `--check-memory`، وتعلّم المكتبة منتهية. **ولا
تحرر الـ heap**؛ النظام يحرره عند انتهاء العملية.

## 4. الذاكرة والملكية

- لا يعبر كائن يديره الـ garbage collector أبدًا. الـ statics وحدها تُبقي الكائنات حية بين النداءات؛ والـ host
  لا يمسك أي root.
- ‏buffer الـ host يصل كمؤشر وطول؛ و `FFI.slice` تراه. ويبقى ملك الـ host.
- المؤشر الخارج هو ذاكرة يدوية (`Memory.allocate`) أو ذاكرة أعطاها الـ host. **ذاكرة NAWA تحررها دالة من
  المكتبة**، وليس `free()` أبدًا. كل export يجب أن يقول من يحرر ماذا؛ والـ compiler لا يقدر يثبت ذلك.
- `FFI.slice` تقبل الذاكرة الأجنبية فقط، و `p.read()` بالفحص تقبل ذاكرة تعرفها NAWA أو ذاكرة أعطاها C. يجب
  أن تعرف الدالة أيهما تنتظر: ذاكرة `Memory.allocate` الراجعة لا تُعطى لـ `FFI.slice`.
- تعليقات الـ header تقول أي المؤشرات قد يكون NULL. و `native record` يظهر في الـ header مع تأكيدات على
  حجمه ومحاذاته ومكان كل حقل.
- `NAWA_MAX_MEMORY` و `Memory.limit` يعدّان ذاكرة NAWA فقط.

## 5. الأخطاء

لا تقول الـ exports ‏`throws`، ولا يعبر خطأ ولا unwinding إلى C. الفشل القابل للاسترداد يُلتقط بالداخل ويكون
نتيجة عادية: كود حالة، أو حقل في record أعطاه الـ host. ‏exception من C++ أو `longjmp` عبر frames ‏NAWA سلوك
غير معرَّف. ودالة C ‏`external` تنهي العملية بنفسها خارج ما تضمنه NAWA.

## 6. القرارات

1. الصياغة `@export` / `@export("c_name")`.
2. الأخطاء القاتلة تنهي الـ host، لهذا الـ ABI التجريبي فقط. لا `setjmp`/`longjmp`.
3. ‏`init`/`shutdown` صريحتان؛ ‏thread مالك واحد ومكتبة واحدة في العملية؛ لا reentrancy ولا `init` ثانية ولا
   تفريغ.
4. التوقيعات غير المدعومة و `main` مع الـ exports و `Env.exit` تُرفض.
5. ‏NIR تبقى الإصدار 5؛ والـ runtime يُعرَّف بـ hash في رمز.
6. المكتبة الثابتة المدمجة، والـ callbacks، والـ structs بالقيمة، والـ variadic exports، والتحميل وقت التشغيل
   ليست من هذه المرحلة.
