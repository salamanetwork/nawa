# NIR: التمثيل الوسيط لـ Nawa (مرحلة M2)

[English](../en/NIR.md) | [العربية](NIR.md)

الحالة: **منفذ.** ‏NIR هو المسار الوحيد من الواجهة إلى الـ backend. بدأ تصميمًا لمترجم Rust، والواجهة المكتوبة بـ NAWA تستعمل نفس الشكل (`selfhost/Nir.nw` و `selfhost/Lower.nw`).

## 1. الفكرة

```
checker → lowering → NIR ─┬─> bytecode ─> VM
                          └─> LLVM IR           (M3)
```

NIR هو آخر موضع يحمل «معنى» Nawa. وأي backend يقرؤه وحده، ولا يرى شجرة البرنامج.
**لن يتغير الـ VM في M2:** سنولّد الـ bytecode الحالي من NIR بدل توليده من الشجرة.

## 2. القواعد
1. لكل register ولكل local نوع مكتوب.
2. لا شيء ضمني: التحويلات، وفحص المدى، والعقود، ومسار الأخطاء كلها تعليمات ظاهرة.
3. الدالة مجموعة blocks، ينتهي كل منها بقفزة أو `ret` أو `throw`.
4. الـ locals خانات تُقرأ وتُكتب (ليست SSA). ويحوّلها LLVM إلى SSA تلقائيًا.
5. مع كل تعليمة رقم السطر، من أجل رسائل الأخطاء.

## 3. الأنواع

| NIR | Nawa |
|---|---|
| `i64` `u64` `f64` `f32` `bool` `char` | `Int` `UnsignedInteger64` `Float` `Float32` `Bool` `Char` |
| `dec` `str` | `Decimal` `String` |
| `obj C` | class أو record أو enum |
| `array T` `map K V` `tuple (..)` `list` | المجموعات |
| `fn (..) -> T` | الدوال كقيم |
| `opt T` | `T?` |
| `any` | `Any` |

تبقى الأنواع المحدودة (`Byte` وأخواتها) `i64` في NIR، ومعها تعليمة `fit`. أما تحديد حجمها الفعلي فقرار للـ backend.

## 4. التعليمات (أهم المجموعات)

| المجموعة | أمثلة |
|---|---|
| ثوابت ونقل | `const` `load` `store` |
| حساب (النوع جزء من التعليمة) | `add.i64` `add.dec` `add.str` `lt.f64` |
| فحص | `fit byte` `require` `ensure` `invariant` `assert` |
| تحويل | `int_to_dec` `wrap` (إلى `opt` أو `any`) `unwrap` `is C` `parse.i64` |
| كائنات ومجموعات | `new` `getfield` `setfield` `index` `setindex` `slice` `len` |
| استدعاء | `call f` `callvirt slot` `calliface name` `callvalue` `native Builtin` |
| تحكم | `jump` `branch` `ret` `throw` |

الاستدعاء الذي قد يرمي خطأ يُكتب بمخرجين: `call f(..) -> ok b2, error b7`.

## 5. مثال

```
function total(prices as Array of Int) as Int
    requires prices.length > 0
    var sum = 0;
    for p in prices do
        sum += p;
    end
    return sum;
end
```

```
fn total(%prices: array i64) -> i64
  locals $sum: i64, $i: i64
b0:
  %0 = len %prices
  %1 = gt.i64 %0, 0
  require %1                     ; line 2
  $sum = const.i64 0
  $i = const.i64 0
  jump b1
b1:
  %2 = load $i
  %3 = len %prices
  branch lt.i64 %2, %3 ? b2 : b3
b2:
  %4 = index %prices, %2
  $sum = add.i64 (load $sum), %4  ; overflow خطأ
  $i = add.i64 %2, 1
  jump b1
b3:
  ret (load $sum)
```

سيطبع الأمر `nawa ir file.nw` هذه الصورة، وسنقارنها في الاختبارات.

## 6. مشكلة يجب حلها: الدوال العامة

تُنشأ من الـ generic **classes** نسخة لكل نوع. لكن الـ generic **functions** ودوال `extend` على `Array of T` تُترجم مرة واحدة دون معرفة `T`. هذا يعمل في الـ VM، ولا يصلح مع NIR ذي الأنواع.

**المقترح: نسخة لكل نوع** (monomorphization)، كما في Rust:
- `first of Int` و`first of String` دالتان في NIR.
- الناتج سريع، ونوع كل قيمة معروف للـ GC.
- العيب: الملف الناتج أكبر. وإذا ولّدت دالة أنواعًا بلا نهاية كان ذلك خطأ بحد أقصى، كما في الـ classes.

البديل أن يصبح كل `T` من نوع `any` وقت التشغيل: كود أصغر، لكنه أبطأ ومعقد في LLVM.

## 7. المتحقق (verifier)

دالة تراجع NIR بعد توليده: صحة أنواع كل تعليمة، وإغلاق كل block، وتعريف كل register قبل استخدامه.
وتعمل في كل الاختبارات، فيظهر خطأ الـ lowering في موضعه بدل أن يصير سلوكًا غريبًا في الـ VM.

## 8. خطوات التنفيذ

يبقى المترجم القديم هو الافتراضي حتى آخر خطوة، ويُجرَّب الجديد بجواره.

| # | الخطوة | تُعد منتهية عندما |
|---|---|---|
| 2.1 | هياكل NIR والطباعة والمتحقق | يرفض المتحقق NIR خاطئًا مكتوبًا باليد |
| 2.2 | lowering للأرقام والشروط والحلقات والدوال، ومنه bytecode | يتطابق ناتج برامج هذا الجزء مع القديم |
| 2.3 | النصوص والمجموعات والـ classes والعقود | كما سبق |
| 2.4 | الأخطاء والـ lambdas و`match` والـ generics | كما سبق |
| 2.5 | REPL و`nawa test` | تنجح كل الاختبارات بالمترجم الجديد |
| 2.6 | مقارنة السرعة، ثم حذف المترجم القديم | ليس أبطأ بأكثر من 10% |

كل خطوة commit مستقل، ويجب أن ينجح الـ CI على Windows وUbuntu.

**الحالة:** انتهت M2 (من 2.1 إلى 2.6). ‏NIR هو المسار الوحيد، وحُذف المترجم القديم، ولا يوجد `NAWA_NIR`.
صار `src/compiler.rs` يرتّب الدوال فقط، والكود كله من `nir::lower` ثم `nir::verify` ثم `nir::bytegen`.
تأخذ الدوال العامة نسخة لكل نوع. وبعد 200 نسخة تخدم النسخة ذات الأنواع `any` الباقي.
ناتج المترجم القديم محفوظ في `src/nir/expected`، وتقارن الاختبارات به.
يطبع `nawa ir file.nw` الدوال التي لها اسم.

## 9. قرارات تحتاج إلى رأيك
1. **نسخة لكل نوع للدوال العامة** (القسم 6). أرشّح نعم.
2. **يبقى الـ VM قائمًا على الـ stack كما هو** في M2، ونغيّره لاحقًا إذا احتجنا إلى السرعة. أرشّح نعم.
