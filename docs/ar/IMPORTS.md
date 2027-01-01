# الاستيراد (Imports)

[English](../en/IMPORTS.md) | [العربية](IMPORTS.md)

محلِّل واحد يقرأ كل أشكال `import`. تُقرأ كلها قبل تشغيل أي شيء، ولا يهم ترتيبها.

| الشكل | المعنى |
| --- | --- |
| `import Nawa.Math;` | module |
| `import Nawa.*;` | كل الـ modules القياسية عدا `FFI` (دون المجلدات الفرعية) |
| `import shop.Order as o;` | الـ module باسم آخر: `o.total` |
| `import total from shop.Order;` | شيء واحد من module |
| `import total as sum from shop.Order;` | شيء واحد باسم آخر |
| `import { sin, cos } from Nawa.Math;` | عدة أشياء؛ ويجوز وضع فاصلة بعد الأخير |
| `import { Math, File } from Nawa;` | عدة modules من جذر واحد |
| `import { Math, IO.{File, Path} } from Root;` | مجموعات داخل مجموعات، على عدة أسطر |
| `import { Nawa.Math, shop.Order };` | عدة جذور |
| `import Nawa.{IO, Math};` | مثل `{ IO, Math } from Nawa` |

كلمة `from` لها معنى خاص هنا فقط. يُعد آخر اسم في المسار module إذا وُجد module بهذا الاسم، وإلا فهو
شيء من الـ module الذي قبله. وفي الـ modules القياسية يجوز أيضًا أخذ static من الـ class الذي يحمل اسم
الـ module (فـ `sqrt` هي `Math.sqrt`).

يُعد خطأً أن يعطي استيرادان اسمًا واحدًا لشيئين مختلفين، أو أن يُطلب اسم ليس في الـ module، أو اسم
private، أو اسم يعرّفه الملف نفسه.

## ما الذي يُخفى

إذا أخذ ملف أشياء منفردة من module من تأليفك، ولم يستورد الـ module كاملًا، فلا يمكنه استعمال بقية
أسمائه. أما الـ modules القياسية فتظل ظاهرة للبرنامج كله كما كانت: أخذ أشياء منها يفحص الأسماء ولا
يخفي شيئًا.

## ما لم يُنفَّذ بعد

لا يستطيع الملف أن يعيد تصدير ما يستورده صراحةً؛ وأسماء الـ module المستورد دون `as` مشتركة مع البرنامج
كله كما كانت. والـ front end القديم (`--legacy-front`) ومحلل أسطر الـ REPL يقرآن الأشكال القديمة فقط.

## مثال

```nawa
import Nawa.IO;
import Nawa.Math as M;
import { sqrt, abs as absolute } from Nawa.Math;
import File as NativeFile from Nawa.File;
import { Math, File } from Nawa;

function main() as Void
    echo! M.Math.sqrt(4.0);
    echo! sqrt(9.0);
    echo! absolute(-3);
    echo! NativeFile.exists("no such file");
end
```

```text
2.0
3.0
3
false
```
