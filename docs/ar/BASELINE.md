# Baseline: نقطة الرجوع

> **مؤرشف:** سجل تاريخي لا يُحدَّث، وقد يصف سلوكًا قديمًا. الحالي في [الفهرس](INDEX.md). [English](../en/history/BASELINE.md)

| البند | القيمة |
|---|---|
| Tag | `v0.5.0` (commit `845d7e7`) |
| CI على الـ tag | ناجح على Windows و Linux |
| Rust المستخدم محليًا | rustc 1.100.1 (20ddd0171 2026-11-25) |
| clang المستخدم محليًا | Ubuntu clang version 18.1.3 (1ubuntu1) |

يستخدم الـ CI ‏LLVM 23، أما الجهاز الذي أُجري عليه القياس محليًا فعليه LLVM 18.

## البناء من الأول

```text
git checkout v0.5.0
cargo build --release
cargo test --release          # محتاج clang للاختبارات native
nawa setup                    # مرة واحدة
nawa build selfhost/nawac.nw -o nawac
```

في الإصدار `v0.5.0` crash معروف: recursion عميق داخل `spawn` بدوال كبيرة. وقد أُصلح بعده.

## أنواع الاختبارات

| النوع | المكان |
|---|---|
| سلوك مكتوب يدويًا (stdout ورسالة الخطأ)، على الـ VM و native | `tests/baseline/` |
| اللغة والـ VM | `src/*.rs` و `tests/all_features/` |
| LLVM native | `src/llvm/tests.rs` |
| أخطاء الترجمة | `tests/mistakes.txt` |
| مقارنة المترجمين والـ bootstrap | `tests/selfhost.rs` |

## قيود ما زالت موجودة

قائمة القيود في [AI Handoff](AI-HANDOFF.md) قسم 5، وفي [فصل 4](4-usage-future.md).
