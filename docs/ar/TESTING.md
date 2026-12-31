# الاختبارات والقياسات

[English](../en/TESTING.md) | [العربية](TESTING.md)

## التشغيل

```sh
cargo test --release                       # everything; long
cargo test --release --test front          # one group
cargo test --release --test bootstrap      # module bootstrap
python3 tools/check_docs.py target/release/nawa   # documentation
```

| المتغير | أثره على الاختبارات |
| --- | --- |
| `NAWA_REQUIRE_CLANG=1` | الفشل بدل التخطي لو `clang` غير موجود |
| `NAWA_CHECK_BUILD=1` | كل برنامج اختبار للـ VM يُبنى native أيضًا ويقارن |
| `NAWA_GC_STRESS=1` | البرنامج المبني يجمع قبل كل حجز |

## المجموعات

| أين | ماذا |
| --- | --- |
| unit tests في `src/` | lexer و parser و VM و GC وقارئ الـ module والـ buffers، ووثائق تُقارن أمثلتها |
| `tests/all_features.rs` | كل ميزات اللغة |
| `tests/selfhost.rs` | الواجهة المكتوبة بـ NAWA مقابل واجهة Rust |
| `tests/front.rs` | الواجهة الافتراضية: برامج وجلسات REPL والملكية والاستعارة |
| `tests/memory.rs` | ذاكرة managed و owned و borrowed ويدوية معًا، وحالات الرفض، وتكرار الفشل في REPL |
| `tests/multiline.rs` | برنامج واحد بسطر وبعدة سطور: الـ module والناتج نفسهما؛ الإدخال الخاطئ؛ الـ REPL |
| `tests/locations.rs` | المدى الدقيق للتقارير وملاحظاتها؛ سطور وقت التشغيل على VM و native؛ مدى الـ tokens وأجزاء لا تُضيع حرفًا |
| `selfhost/boundaries.nw` | حدود المواضع و `SourceMap`، مبنية مباشرة (يشغّلها `tests/locations.rs`) |
| `tests/module.rs` | برامج الـ module تعطي نفس الناتج والأخطاء وكود الخروج، والملفات التالفة |
| `tests/bootstrap.rs` | الأجيال متطابقة byte-for-byte |
| `tests/native.rs` | تخطيط C و FFI وفحوص الذاكرة و GC roots |
| `tests/library.rs` | مكتبات C: ‏hosts بلغة C، والـ header، والمكتبة المشتركة، والرموز، والحالات القاتلة، وعدم تطابق الـ runtime |
| `tests/baseline.rs` | baseline مسجل |

**الاختبارات السالبة:** ‏`tests/newfront/mistakes.txt` فيه برامج يجب رفضها، بينها `---`، وأول سطر هو الرسالة المتوقعة. **Regression:** كل عيب يُصلح يأخذ حالة. **التطابق:** حيث ينطبق الاثنان يجب أن يتطابق ناتج وأخطاء وكود خروج الـ VM والـ native.

## الـ CI

| الـ workflow | متى | ماذا يفعل |
| --- | --- | --- |
| `CI` | push و pull request | ‏Linux و Windows مع LLVM 23: بلا تحذيرات (`-D warnings`)، وكل الاختبارات مع `NAWA_CHECK_BUILD`، والـ bootstrap، وفحص التوثيق |
| `Dist` | push | يبني التوزيعة ويجربها في containers نظيفة |
| `Bench` | انظر ملف الـ workflow | الأزمنة والذاكرة |

## القياسات

البرامج في `bench/`، و `tools/bench.py` يقيس الوسيط وزمن البدء والذاكرة، و `bench/newfront/{arrays,owned,borrow,ownership}/run.py <nawa>` تقيس ميزة واحدة.

سجّل مع كل رقم: التاريخ، والـ commit، والجهاز، ونظام التشغيل، ونسخة `clang`، وعدد المرات والمدى. لا تقارن أرقام جهازين مختلفين. القياس المحسّن قد يحذف العمل الذي يقيسه (inlining أو حذف الحجز)، فالرقم الصغير لا يثبت أن الشيء مجاني. النتائج السابقة محفوظة في وثيقة كل ميزة وفي [سجل الـ NIR module](NIR-MODULE-POC.md). النتائج المقاسة لا تُعدَّل بل يُضاف إليها.
