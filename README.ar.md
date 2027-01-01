<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="branding/logo/svg/nawa-logo-dark.svg">
    <img alt="شعار NAWA" src="branding/logo/svg/nawa-logo-light.svg" width="140">
  </picture>
</p>

<h1 align="center">NAWA</h1>

<p align="center"><strong>حيث تلتقي البساطة بالقوة.</strong></p>

[English](README.md) | [العربية](README.ar.md)

[![CI](https://github.com/salamanetwork/nawa/actions/workflows/ci.yml/badge.svg)](https://github.com/salamanetwork/nawa/actions/workflows/ci.yml)
[![Dist](https://github.com/salamanetwork/nawa/actions/workflows/dist.yml/badge.svg)](https://github.com/salamanetwork/nawa/actions/workflows/dist.yml)

‏NAWA لغة برمجة عامة الغرض بأنواع ثابتة، و**البرمجة بالعقود** جزء منها. البرنامج يعمل على
virtual machine خاصة بها بـ bytecode، أو يُبنى ملفًا تنفيذيًا native عن طريق LLVM. والواجهة
الأمامية للمترجم مكتوبة بـ NAWA نفسها.

هدفها صياغة مقروءة تبقى بسيطة للبرامج اليومية، مع توفر الملكية والذاكرة اليدوية والتعامل مع C حين يحتاج
البرنامج تحكمًا أكبر.

> **Simple by Design. Safe by Default. Powerful by Choice. Built to Evolve.**

**الحالة:** الإصدار 0.5، قيد التطوير. ليست جاهزة للاستخدام الإنتاجي، واللغة ومكتباتها قد تتغير.

## لماذا NAWA

- **العقود جزء من اللغة:** `requires` و `ensures` و `invariant` و `old` و `result`.
- **لغة واحدة بأكثر من مستوى:** ذاكرة managed افتراضيًا، و buffers مملوكة مع borrowing حين تريد
  تحريرًا حتميًا، ومؤشرات `unsafe` حين تحتاج تحكمًا كاملًا.
- **نفس البرنامج بطريقتين:** `nawa app.nw` يبدأ فورًا، و `nawa build app.nw` يعطي ملفًا native.
  والمفروض أن يتطابق الناتج والأخطاء.
- **بلا أي Rust crates خارجية**، ومترجم يستطيع بناء نفسه.

مناسبة لأدوات سطر الأوامر، وأتمتة الشبكات، والتعليم، وتجارب تصميم اللغات والمترجمات. مكتبات
الويب و AI و Embedded وما شابه لم تُكتب بعد.

## ما يعمل الآن

| المجال | الحالة |
| --- | --- |
| أنواع ثابتة، واستنتاج النوع، و nullable `T?`، و `Any` مع `is` | منفذ |
| الدوال، والمعاملات بالاسم والقيم الافتراضية، و `params`، والدوال كقيم، و closures | منفذ |
| classes و records و structs و interfaces و abstract و properties | منفذ |
| Generics، و `enum` ببيانات، وأنماط `match` | منفذ |
| العقود، والأخطاء مع `throws` معلنة، و `defer`، و `Result of T` | منفذ |
| Tasks و channels (تعاونية، على thread واحد) | منفذ |
| Macros، و modules، وبلوكات test، و REPL | منفذ |
| `let` و `auto` و `mut` و `immut` مع definite assignment، ومعاملات `by reference` | منفذ |
| المصفوفات المستطيلة والمتداخلة | منفذ، والتخزين المضغوط في الـ native فقط |
| الذاكرة بالـ garbage collector | منفذ |
| `OwnedBuffer` و `move` و `View` و `MutableView` و `borrow` | منفذ مع [قيود مؤقتة](docs/ar/OWNERSHIP.md) |
| المؤشرات و Slice والذاكرة اليدوية و `unsafe` واستدعاء C و `Nawa.FFI` | منفذ للبرامج المبنية على x86-64 |
| [مكتبات يناديها C](docs/ar/EXPORTS-RFC.md) (`@export` و object و header و `.so` و DLL) | تجريبي، x86-64 ‏Linux و Windows؛ والخطأ القاتل ينهي الـ host |
| الواجهة المكتوبة بـ NAWA والـ bootstrap عبر NIR module | منفذ |
| Function extensions | تجريبي |
| النقل على الفروع والحلقات، وإعادة إسناد buffer مملوك | منفذ |
| ‏reborrowing، ومدير حزم، و LSP، ومعماريات أخرى | مخطط |

## البداية السريعة

تحتاج Git و Rust (يكفي `cargo` المستقر)، و **clang** لبناء واجهة NAWA. الـ CI يستخدم LLVM 23.1.

Linux:

```sh
git clone https://github.com/salamanetwork/nawa.git
cd nawa
cargo build --release
target/release/nawa --legacy-front build selfhost/module.nw -o target/release/nawa-front
export NAWA_LIBRARY="$PWD/lib/Nawa"
target/release/nawa --version
target/release/nawa examples/classes.nw
```

Windows (PowerShell):

```powershell
git clone https://github.com/salamanetwork/nawa.git
cd nawa
cargo build --release
.\target\release\nawa.exe --legacy-front build selfhost\module.nw -o target\release\nawa-front.exe
$env:NAWA_LIBRARY = "$PWD\lib\Nawa"
.\target\release\nawa.exe --version
.\target\release\nawa.exe examples\classes.nw
```

وعندما يكون `nawa` في الـ path:

```sh
nawa app.nw                 # run
nawa build app.nw -o app    # native executable
nawa test app.nw            # run the test blocks
nawa                        # REPL
nawa --legacy-front app.nw  # the old front end written in Rust (Stage 0)
```

`import shop.Order;` تحمّل `shop/Order.nw` بجوار الملف الرئيسي. التفاصيل في
[البداية](docs/ar/GETTING-STARTED.md)، ومنها توزيعة مكتفية بنفسها.

## برنامج صغير

```nawa
import Nawa.IO;

class Account
    invariant self.balance >= 0

    private
        var balance as Int = 0;
    end

    public
        function deposit(value as Int) as Void
            requires value > 0
            ensures self.balance == old(self.balance) + value

            self.balance += value;
        end

        function total() as Int
            return self.balance;
        end
    end
end

function main() as Void
    var account = new Account();
    account.deposit(50);
    echo! "Balance: ${account.total()}";
end
```

```text
Balance: 50
```

## المنظومة

- **هذا الـ repository:** اللغة، والمترجم، والـ VM، والـ native runtime، ومكتبة `Nawa.*` الصغيرة
  المرفقة (`lib/Nawa`).
- **NAWA Standard Library و NDL وسجل الحزم:** مشاريع منفصلة، في بدايتها وغير منشورة للعامة بعد.
  لا يوجد مدير حزم اليوم.

## التوثيق

- [فهرس التوثيق](docs/ar/INDEX.md)
- [البداية](docs/ar/GETTING-STARTED.md) · [دليل اللغة](docs/ar/GUIDE.md) ·
  [مرجع اللغة](docs/ar/REFERENCE.md) · [سطر الأوامر](docs/ar/CLI.md)
- [خارطة الطريق](docs/ar/ROADMAP.md) · [سجل التغييرات](CHANGELOG.ar.md)

## المساهمة والمشاكل والأمان

- [المساهمة](CONTRIBUTING.ar.md)
- الأخطاء والاقتراحات: [GitHub issues](https://github.com/salamanetwork/nawa/issues)
- [الأمان](SECURITY.ar.md)
- الإصدارات Git tags (من `v0.1.0` إلى `v0.5.0`). و `main` متقدم عن آخر tag.

## الرخصة

مرخّصة بإحدى رخصتين تختار منهما: [Apache License, Version 2.0](LICENSE-APACHE) أو [MIT](LICENSE-MIT) ‏(`MIT OR Apache-2.0`). حقوق النشر (c) 2026 أحمد سلامة. لا يستعمل الـ repository أي crate خارجي. البرنامج الذي يصنعه `nawa build` يحوي runtime لغة NAWA، وهو تحت الرخصتين نفسيهما.
