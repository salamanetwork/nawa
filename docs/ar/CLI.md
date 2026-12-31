# مرجع سطر الأوامر

[English](../en/CLI.md) | [العربية](CLI.md)

## الشكل

```text
nawa [--warnings | --warnings-as-errors] [--legacy-front | --new-front] [command] [arguments]
```

مجموعتا الخيارات تُكتبان **قبل** الأمر وبهذا الترتيب.

## الأوامر

| الأمر | ما يفعله |
| --- | --- |
| `nawa` أو `nawa repl` | جلسة تفاعلية. بداخلها: `:help` و `:reset` و `:quit` |
| `nawa <file.nw> [arguments]` | يشغّل البرنامج، والـ arguments تصل إلى `main` في `args` |
| `nawa test <file.nw>` | يشغّل بلوكات `test` |
| `nawa build <file.nw> [-o name] [options]` | يصنع ملفًا تنفيذيًا native. يحتاج `clang` |
| `nawa build <lib.nw> --emit-object \| --shared \| --emit-header <file.h>` | مكتبة لـ C من دوال [`@export`](EXPORTS-RFC.md) |
| `nawa link <file.ll> -o name` | يعطي LLVM IR جاهزًا (من المترجم المكتوب بـ NAWA) إلى `clang` مع الـ runtime |
| `nawa setup [folder]` | يكتب المكتبة والـ runtime اللذين يحتاجهما `nawac` (الافتراضي `~/.nawa`) |
| `nawa ir <file.nw>` | يطبع NIR للدوال التي لها اسم (الواجهة القديمة) |
| `nawa tokens <file.nw>` | يطبع الـ tokens، واحدة في السطر |
| `nawa run-module [--test] [--sources <folder>]... <module.nwm> [arguments]` | تجريبي: يشغّل [NIR module](NIR-MODULE.md) |
| `nawa --version` أو `-V` | الإصدار والواجهة المستعملة |
| `nawa --help` أو `-h` | طريقة الاستعمال |

وفيه أوامر لفحص المترجم تستعملها الاختبارات التي تقارن الواجهتين: `expressions` و `statements` و `tree` و `linked` و `declarations` و `checked` و `prepared`. مخرجها ليس واجهة ثابتة.

## خيارات build

| الخيار | معناه |
| --- | --- |
| `-o name` | اسم الملف التنفيذي |
| `--emit-llvm` | يكتب LLVM IR |
| `--no-source` | لا يحتفظ بسطور المصدر داخل الملف (الأخطاء تعرض الملف والسطر فقط) |
| `--check-memory` | يفحص الذاكرة اليدوية (`unsafe`) و[الـ buffers المملوكة](OWNERSHIP.md) وقت التشغيل. أبطأ. انظر [Systems](SYSTEMS.md) |
| `--link <library>` | يربط ملف object أو مكتبة لـ `external function` (‏`--link sum.o` و `--link m`) |
| `--emit-object` | ملف object للمكتبة (`.o` أو `.obj`) بلا runtime |
| `--shared` | مكتبة مشتركة (`.so` أو `.dll` و `.lib`) |
| `--emit-header <file.h>` | ‏header الـ C للمكتبة |
| `--library-name <name>` | ‏prefix الـ `init` و `shutdown` (الافتراضي: اسم الملف) |

## الواجهتان

الافتراضي هو الواجهة **المكتوبة بـ NAWA** (`nawa-front` بجوار `nawa`). و `--legacy-front` تختار المكتوبة بـ Rust ‏(Stage 0)، وهي باقية للـ bootstrap وللمقارنة. ‏`nawa` لا يرجع إليها أبدًا بصمت. الميزات المضافة بعد التحويل موجودة في الجديدة فقط: `let`/`auto`/`mut`/`immut`، و `by reference`، و `;` الاختيارية، و attributes والتحذيرات، والمصفوفات المستطيلة، والملكية والاستعارة، والمؤشرات و FFI.

## متغيرات البيئة

| المتغير | أثره |
| --- | --- |
| `NAWA_FRONT` | مسار `nawa-front` |
| `NAWA_LIBRARY` | فولدر مكتبة `Nawa` (الافتراضي `lib/Nawa` بجوار `nawa`) |
| `NAWA_LEGACY_FRONT=1` | استعمال الواجهة القديمة (يُتجاهل لو `NAWA_FRONT` مضبوط) |
| `NAWA_WARNINGS=1` أو `error` | مثل `--warnings` و `--warnings-as-errors` |
| `NAWA_CLANG` | الـ `clang` المستعمل في البناء |
| `NAWA_CHECK_MEMORY=1` | مثل `--check-memory`، ويُقرأ وقت البناء (ومن `nawac` أيضًا) |
| `NAWA_HOME` | أين يبحث `nawac` عما كتبه `nawa setup` |
| `NAWA_MAX_MEMORY` | حد ذاكرة البرنامج بالـ bytes (الافتراضي 4GiB) |
| `NAWA_TIMINGS=1` | يطبع أزمنة تحميل الـ module |

لاختبار التنفيذ نفسه: `NAWA_GC_STRESS=1` (البرنامج المبني يجمع قبل كل حجز) و `NAWA_GC_STATS=1` (يذكر دورات الجمع).

‏`.cargo/config.toml` يضبط `NAWA_LEGACY_FRONT=1` لـ `cargo run` و `cargo test` حتى يعمل `nawa` المبني حديثًا بلا `nawa-front`.

## أكواد الخروج

| الكود | المعنى |
| --- | --- |
| 0 | نجاح |
| 1 | خطأ ترجمة أو تشغيل، أو عقد مكسور، أو استثناء غير ممسوك، أو اختبار فاشل |
| 2 | استعمال خاطئ للأمر |
| غيرها | ما مرره البرنامج إلى `Env.exit(code)` |

الكود 101 معناه أن المترجم نفسه انهار: أبلغ عنه.

## المنصات

‏Linux x86-64 و Windows x86-64 يُبنيان ويُختبران في الـ CI. الأوامر واحدة، والملفات التنفيذية تنتهي بـ `.exe` على Windows. المنصات الأخرى غير مختبرة.
