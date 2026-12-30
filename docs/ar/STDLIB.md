# المكتبة القياسية والمنظومة

[English](../en/STDLIB.md) | [العربية](STDLIB.md)

## ثلاث طبقات

| الطبقة | ما هي | أين |
| --- | --- | --- |
| مبنية | الأنواع الأساسية والنصوص والمجموعات و `Console` و `Memory` و `Result` | `lib/Nawa/Core.nw` وتُحمَّل دائمًا |
| مكتبة `Nawa.*` | الوحدات تحت، وتأتي مع المترجم | `lib/Nawa` |
| مشاريع منفصلة | NAWA Standard Library و NDL وسجل الحزم | repositories أخرى، في بدايتها وغير عامة |

الدالة المعلّمة `native` في `lib/Nawa` ينفذها الـ runtime (بـ Rust). مكتبات الطرف الثالث ملفات `.nw` عادية تنسخها بجوار برنامجك: **لا يوجد مدير حزم**. مكتبات C تُستعمل بـ `external function` و `--link` ([Systems](SYSTEMS.md)).

## الوحدات

‏`Nawa.` محجوزة للمكتبة المرفقة، والأسماء غير الموجودة في الجدول غير منفذة بعد.

| الـ import | المحتوى |
| --- | --- |
| `Nawa.IO` | `echo!` |
| `Nawa.Math` | `Math.abs` `min` `max` `sqrt` `approxEqual` |
| `Nawa.File` | `File.read` `write` `append` `lines` `readBytes` `writeBytes` `exists` `delete` |
| `Nawa.Directory` | `Directory.list` `create` `delete` (الفارغ فقط) `exists` |
| `Nawa.Path` | `Path.join` `name` `stem` `extension` `parent` |
| `Nawa.Process` | `Process.run(program, args, timeout)` |
| `Nawa.Env` | `Env.get` `exit` |
| `Nawa.Time` | `Time.now` `sleep` |
| `Nawa.Random` | `Random(seed)` و `between` و `shuffle` (ليست للأسرار) |
| `Nawa.Text` | `StringBuilder` |
| `Nawa.Json` | `Json.parse` و `write` و `pretty` و `Serializable` |
| `Nawa.Event` | `Event of T` |
| `Nawa.Types.*` | الأنواع المحددة الحجم (`Byte` و `Int32` و `Float32` ...) |

بلا import: ‏`Console.writeLine` / `readLine` / `error`، و `Memory.collect` / `used` / `owned` / `limit`، ودوال النصوص والمصفوفات، و `Set of T`، و `Result of T`، و `Channel` و `spawn` و `Scheduler`.

‏`Decimal` نوع مبني. دوال الملفات تبلغ عن الفشل بـ `null` أو `false` ولا ترمي. الأمثلة في [الدليل](GUIDE.md#18-المكتبة-القياسية).

لكل التواقيع اقرأ المصادر في `lib/Nawa`: لا يوجد مرجع مولّد بعد.
