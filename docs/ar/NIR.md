# NIR: التمثيل الوسيط لـ Nawa (مرحلة M2)

[English](../en/NIR.md) | [العربية](NIR.md)

الحالة: **منفذ.** ‏NIR هو المسار الوحيد من الواجهة إلى الـ backend. بدأ تصميمًا لمترجم Rust، والواجهة المكتوبة بـ NAWA تستعمل نفس الشكل (`selfhost/Nir.nw` و `selfhost/Lower.nw`).

## 1. الفكرة

```
checker → lowering → NIR ─┬─> bytecode ─> VM
                          └─> LLVM IR           (M3)
```

NIR هو آخر مكان فيه "معنى" Nawa. أي backend بيقرأه بس، وما بيشوفش شجرة البرنامج.
**الـ VM مش هيتغير في M2:** هنولّد الـ bytecode الحالي من NIR بدل ما نولّده من الشجرة.

## 2. القواعد
1. كل register وكل local ليه نوع مكتوب.
2. مفيش أي حاجة ضمنية: التحويلات، وفحص المدى، والعقود، ومسار الأخطاء كلها تعليمات ظاهرة.
3. الدالة عبارة عن blocks، وكل block آخره قفزة أو `ret` أو `throw`.
4. الـ locals خانات بتتقري وتتكتب (مش SSA). LLVM بيحوّلها لـ SSA لوحده.
5. كل تعليمة معاها رقم السطر، عشان رسائل الأخطاء.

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

الأنواع المحدودة (`Byte` وأخواتها) بتفضل `i64` في NIR، ومعاها تعليمة `fit`. تحديد حجمها الفعلي قرار للـ backend.

## 4. التعليمات (أهم المجموعات)

| المجموعة | أمثلة |
|---|---|
| ثوابت ونقل | `const` `load` `store` |
| حساب (النوع جزء من التعليمة) | `add.i64` `add.dec` `add.str` `lt.f64` |
| فحص | `fit byte` `require` `ensure` `invariant` `assert` |
| تحويل | `int_to_dec` `wrap` (لـ `opt` أو `any`) `unwrap` `is C` `parse.i64` |
| objects ومجموعات | `new` `getfield` `setfield` `index` `setindex` `slice` `len` |
| استدعاء | `call f` `callvirt slot` `calliface name` `callvalue` `native Builtin` |
| تحكم | `jump` `branch` `ret` `throw` |

الاستدعاء اللي ممكن يرمي خطأ بيتكتب بمخرجين: `call f(..) -> ok b2, error b7`.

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

الأمر `nawa ir file.nw` هيطبع الشكل ده، وهنقارنه في الاختبارات.

## 6. مشكلة لازم تتحل: الدوال العامة

الـ generic **classes** بتتعمل منها نسخة لكل نوع. لكن الـ generic **functions** ودوال `extend` على `Array of T` بتتترجم مرة واحدة من غير ما تعرف `T`. ده شغال في الـ VM، وما ينفعش مع NIR بأنواع.

**المقترح: نسخة لكل نوع** (monomorphization)، زي Rust:
- `first of Int` و`first of String` دالتين في NIR.
- الناتج سريع، وكل قيمة نوعها معروف للـ GC.
- العيب: الملف الناتج أكبر. ولو دالة بتولّد أنواع من غير نهاية يبقى خطأ بحد أقصى، زي الـ classes.

البديل إن كل `T` تبقى `any` وقت التشغيل: كود أصغر، بس أبطأ ومعقد في LLVM.

## 7. المتحقق (verifier)

دالة بتراجع NIR بعد توليده: أنواع كل تعليمة صح، وكل block مقفول، وكل register متعرّف قبل استخدامه.
بتشتغل في كل الاختبارات، فغلطة في الـ lowering تظهر في مكانها بدل ما تبقى سلوك غريب في الـ VM.

## 8. خطوات التنفيذ

المترجم القديم يفضل هو الافتراضي لحد آخر خطوة، والجديد يتجرب جنبه.

| # | الخطوة | تعتبر خلصت لما |
|---|---|---|
| 2.1 | هياكل NIR والطباعة والمتحقق | المتحقق بيرفض NIR غلط مكتوب بالإيد |
| 2.2 | lowering للأرقام والشروط والحلقات والدوال، ومنه bytecode | برامج الجزء ده ناتجها مطابق للقديم |
| 2.3 | النصوص والمجموعات والـ classes والعقود | زي اللي فوق |
| 2.4 | الأخطاء والـ lambdas و`match` والـ generics | زي اللي فوق |
| 2.5 | REPL و`nawa test` | كل الاختبارات ناجحة بالمترجم الجديد |
| 2.6 | مقارنة السرعة، وبعدها مسح المترجم القديم | مش أبطأ بأكتر من 10% |

كل خطوة commit لوحدها، والـ CI على Windows وUbuntu لازم ينجح.

**الحالة:** M2 خلصت (2.1 لحد 2.6). NIR هو المسار الوحيد، والمترجم القديم اتمسح، ومفيش `NAWA_NIR`.
`src/compiler.rs` بقى بيرتّب الدوال بس، والكود كله من `nir::lower` ثم `nir::verify` ثم `nir::bytegen`.
الدوال العامة بتاخد نسخة لكل نوع. بعد 200 نسخة، النسخة اللي الأنواع فيها `any` بتخدم الباقي.
ناتج المترجم القديم محفوظ في `src/nir/expected`، والاختبارات بتقارن بيه.
`nawa ir file.nw` بيطبع الدوال اللي ليها اسم.

## 9. قرارات محتاجة رأيك
1. **نسخة لكل نوع للدوال العامة** (قسم 6). أرشّح أيوه.
2. **الـ VM يفضل stack زي ما هو** في M2، ونغيّره بعدين لو احتجنا سرعة. أرشّح أيوه.
