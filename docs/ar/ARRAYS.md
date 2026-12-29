# نظام المصفوفات (مواصفة المرحلة 2)

**الحالة:** ‏2.1 (`Array with depth`) منفذة. الباقي لم يبدأ.

`Array with depth N of T`: ‏N رقم مكتوب من 1 إلى 64 (الثوابت المسماة غير مدعومة بعد). ‏`with` و `depth` ليستا كلمتين محجوزتين. في الواجهة المكتوبة بـ NAWA فقط.

## الموجود اليوم

`Array of T` ديناميكية ومتداخلة وjagged، و literals، و `add` و `removeAt` و `contains` و `sort` و `joinText`، و slicing بنسخ، و `map` و `filter` وغيرها في `Core`. كل عنصر يأخذ اليوم 16 byte (القيمة وعلامة وجودها)، بلا تخزين compact.

## الصيغ المعتمدة

```nawa
var data as Array of Int;                          // ديناميكية (كما هي)
var vector as Array of Int[100];                   // حجم ثابت
var matrix as Array of Int[10, 20];                // مستطيلة [rows, columns]
var m as Array of Double[rows, columns];           // الأحجام وقت التشغيل
var nested as Array with depth 40 of Int;          // متداخلة
matrix[2, 5] = 100;
```

## القواعد

- `Array with depth N of T` هي **نفس نوع** `Array of Array of ... T`. ‏N ثابت موجب، وحده الأقصى 64. لا تُنشأ المصفوفات الداخلية تلقائيًا.
- المستطيلة نوع آخر: rank جزء من النوع، والأحجام ليست منه. تخزين متجاور row-major، ولها `rank` و `shape` و `strides` و `length`.
- Shape لا يتغير بعد الإنشاء.
- الأحجام تُحسب مرة، من اليسار. حجم سالب خطأ. بُعد صفر صالح، والفارغة ليست null.
- فحص overflow على عدد العناصر والـ bytes قبل الحجز، وفحص كل index على بُعده.
- التهيئة بالأصفار فقط للأنواع التي يصلح فيها ذلك. غيرها يحتاج قيمة أولى.
- لا تتغير دلالة `Array of T` ولا `Slice` الحالية. الـ views المتقطعة (strided) نوع منفصل، وتنتظر ضمانات الملكية.

## خطة التنفيذ

| المرحلة | المحتوى |
| --- | --- |
| 2.1 | `Array with depth`: **تم**: في الـ parser، ويتحول للنوع الموجود. VM و native، واختبارات عمق 18 و20 و40 و64 |
| 2.2 | المستطيلة: parser و checker و NIR و VM و native، و `a[i, j]`، وrank ‏20 و40 بأحجام صغيرة |
| 2.3 | تخزين compact للأعداد و `native record`، وقياس الأداء |
| 2.4 | Metadata و iteration و copy و reshape و views الآمنة، ثم `Nawa.Numerics` |

## يُحسم قبل 2.2

- كتابة النوع في توقيع دالة دون أحجام (مقترح: `Array of Double[,]`). صيغة جديدة، فتُعرض على مالك اللغة قبل التنفيذ.
- `var a as Array of Int[100];` بلا `=` يعني إنشاء المصفوفة بأصفارها.
