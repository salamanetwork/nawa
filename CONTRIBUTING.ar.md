# المساهمة في NAWA

[English](CONTRIBUTING.md) | [العربية](CONTRIBUTING.ar.md)

## قبل أن تبدأ

اقرأ [البداية](docs/ar/GETTING-STARTED.md) و[المعمارية](docs/ar/ARCHITECTURE.md). المشروع مرخّص `MIT OR Apache-2.0` ‏([MIT](LICENSE-MIT) و [Apache-2.0](LICENSE-APACHE)). ساهم فقط بكود تملك حق تقديمه تحت هاتين الرخصتين.

## رخصة المساهمات

المساهمة التي تقدمها عمدًا لضمها للمشروع تكون مرخصة `MIT OR Apache-2.0` بلا شروط إضافية. تحتفظ بحقوقك، ولا توجد
اتفاقية مساهمين (CLA) ولا تنازل.

وثّق كل commit بـ [Developer Certificate of Origin 1.1](https://developercertificate.org/): الأمر `git commit -s`
يضيف سطر `Signed-off-by` باسمك وبريدك. أضفه عن نفسك فقط. انظر [الترخيص](docs/ar/LICENSING.md).

## التنظيم

| الفولدر | المحتوى |
| --- | --- |
| `selfhost/` | المترجم المكتوب بـ NAWA (الواجهة المرجعية) |
| `src/` | الـ VM وقارئ الـ module والـ REPL والواجهة القديمة |
| `runtime/` | runtime البرامج الـ native |
| `lib/Nawa/` | المكتبة المرفقة |
| `tests/` و `bench/` و `examples/` و `tools/` | الاختبارات والقياسات والأمثلة والسكربتات |
| `docs/en/` و `docs/ar/` | التوثيق |

## البناء والاختبار

```sh
cargo build --release
target/release/nawa --legacy-front build selfhost/module.nw -o target/release/nawa-front
cargo test --release
python3 tools/check_docs.py target/release/nawa
```

انظر [الاختبارات](docs/ar/TESTING.md).

## القواعد

- **لا Rust crates خارجية.**
- ‏Windows و Linux يعملان، والـ bootstrap يبقى قابلًا للتكرار.
- ‏الـ VM والبرامج الـ native تتصرف بنفس الشكل.
- لا breaking change غير موثق: البرامج القديمة تظل تعمل.
- لا تُضعف أو تحذف اختبارًا ليمر تغيير.
- تجنب الترابط غير الضروري، وأبقِ اللغة بسيطة.

## تغيير المترجم

- ميزات اللغة الجديدة تدخل `selfhost/` فقط. هذا الكود تترجمه الواجهة القديمة، فلا يستعمل إلا ما يقبله Stage 0.
- الميزة التي تمس وقت التشغيل تعمل على الـ VM (‏`src/`) وعلى الـ native (‏`selfhost/Llvm.nw` و `runtime/`).
- تغيير صيغة الـ module يرفع رقم نسختها ([NIR module](docs/ar/NIR-MODULE.md)).
- ابنِ `nawa-front` بعد تغيير `selfhost/`.
- أي ادعاء أداء يحتاج قياسًا ([الاختبارات](docs/ar/TESTING.md#القياسات)).

## إضافة ميزة

1. التغييرات الكبيرة تبدأ بمقترح ([القالب](docs/ar/RFC-INDEX.md)). الـ syntax وضمانات الأمان ونموذج الذاكرة والتبعيات تحتاج قرار المالك.
2. نفّذها مع اختبارات موجبة وسالبة و regression.
3. حدّث التوثيق **بالإنجليزي والعربي** وسجل التغييرات.

## الاتفاقيات

- ‏comments الكود بإنجليزي واضح وبسيط. النص العربي الموجود لا يُحذف.
- رسائل الـ commit وملاحظات الإصدار ووثائق المساهمين بالإنجليزية، وموضوع واحد لكل commit: ماذا تغير ولماذا.
- لا تشغّل `cargo fmt` على المشروع: الكود منسق يدويًا.

## طلبات الدمج والبلاغات

افتح pull request على `main`، ويجب أن ينجح الـ CI على النظامين. بلّغ عن العيوب بأصغر برنامج يظهر المشكلة، والناتج، و `nawa --version`، ونظامك. للمشاكل الأمنية انظر [SECURITY.ar.md](SECURITY.ar.md).
