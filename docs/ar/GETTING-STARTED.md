# البداية: التثبيت والبناء والتوزيع

[English](../en/GETTING-STARTED.md) | [العربية](GETTING-STARTED.md)

## ماذا تحتاج ولأي غرض

| المهمة | تحتاج |
| --- | --- |
| بناء المترجم (`nawa`) | Git و Rust المستقر (`cargo`) |
| بناء واجهة NAWA (`nawa-front`) | ما سبق و `clang` |
| تشغيل برنامج (`nawa app.nw`) | `nawa` و `nawa-front` و `lib/Nawa`. بلا Rust ولا LLVM |
| بناء برنامج native (‏`nawa build`) | وأيضًا `clang` |
| تشغيل برنامج مبني | لا شيء من NAWA، وعلى Linux نسخة glibc متوافقة |
| عمل توزيعة | Python 3 و Cargo و `clang` |

الـ CI يثبّت **LLVM 23.1** وهو الـ `clang` المدعوم. استعمل `NAWA_CLANG` لو لم يكن هو الـ `clang` الذي في الـ path.

## البناء من المصدر

Linux:

```sh
git clone https://github.com/salamanetwork/nawa.git
cd nawa
cargo build --release
target/release/nawa --legacy-front build selfhost/module.nw -o target/release/nawa-front
export NAWA_LIBRARY="$PWD/lib/Nawa"
target/release/nawa --version
```

Windows ‏(PowerShell). ‏`nawa-front.exe` يوضع بجوار `nawa.exe`:

```powershell
git clone https://github.com/salamanetwork/nawa.git
cd nawa
cargo build --release
.\target\release\nawa.exe --legacy-front build selfhost\module.nw -o target\release\nawa-front.exe
$env:NAWA_LIBRARY = "$PWD\lib\Nawa"
.\target\release\nawa.exe --version
```

`nawa --version` لازم يقول `front end: Nawa`. ‏`$env:` و `export` يستمران في الـ terminal الحالي فقط: أضفهما إلى الـ profile أو استعمل توزيعة.

‏`cargo build` بدون `--release` يعطي نسخة debug أبطأ في `target/debug`، وهي مفيدة أثناء العمل على المترجم.

## كيف تُكتشف المكتبة

يبحث `nawa` عن `nawa-front` و `lib/Nawa` بجواره، و `NAWA_FRONT` و `NAWA_LIBRARY` يحددان مكانين آخرين. ملفاتك أنت تُحسب من فولدر الملف الرئيسي: `import shop.Order;` تحمّل `shop/Order.nw`.

## أول برنامج

```nawa
import Nawa.IO;

function main() as Void
    echo! "Hello";
end

test "arithmetic"
    assert 2 + 2 == 4;
end
```

```text
Hello
```

```sh
nawa hello.nw           # run
nawa test hello.nw      # test
nawa build hello.nw -o hello && ./hello
nawa                    # REPL
```

## أمثلة

```sh
nawa examples/classes.nw
nawa examples/inventory.nw
nawa examples/everything.nw
nawa build examples/systems/reading.nw -o reading
```

## التوزيعة

```sh
python3 tools/dist.py dist
```

يحتوي الفولدر على `nawa` و `nawa-front` و `lib/Nawa` و `README.txt`، واتركها معًا. تشغيل البرامج منها لا يحتاج Rust ولا LLVM. الـ workflow ‏`Dist` يبنيها على Linux ‏(Ubuntu 22.04) و Windows ويجربها في containers نظيفة. لم تُجرب على Windows 10 أو 11 لمستخدم.

## التحديث

```sh
git pull
cargo build --release
target/release/nawa --legacy-front build selfhost/module.nw -o target/release/nawa-front
```

**ابنِ `nawa-front` من جديد بعد كل pull دائمًا.** نسخة قديمة بجوار `nawa` جديد قد ترفض syntax جديدة أو تنتج نسخة module يرفضها `nawa`. ولو تستعمل `nawac` شغّل `nawa setup` مرة أخرى.

## اختبارات المشروع

```sh
cargo test --release
cargo test --release --test bootstrap
python3 tools/check_docs.py target/release/nawa
```

انظر [الاختبارات](TESTING.md).

## حل المشاكل

| الرسالة أو العرض | الحل |
| --- | --- |
| `the front end is not at ...` | ابنِ `nawa-front` كما فوق، أو اضبط `NAWA_FRONT` |
| `the library is not at ...` | اضبط `NAWA_LIBRARY` على فولدر `lib/Nawa` |
| `cannot run 'clang'` | ثبّت LLVM، أو اضبط `NAWA_CLANG` على المسار الكامل |
| `module version N is not supported` | ‏`nawa` و `nawa-front` من إصدارين مختلفين: ابنِ الاثنين |
| ميزة جديدة تعطي syntax error | ابنِ `nawa-front` وتأكد أن `nawa --version` يقول `Nawa` |
| `use 'nawa build'` | الميزة (مؤشرات، unsafe، FFI) للبرامج المبنية فقط |
| توزيعة Linux لا تبدأ | الـ glibc في النظام أقدم من الذي بُنيت عليه |
