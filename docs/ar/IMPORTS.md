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

إذا أخذ ملف أشياء منفردة من module، ولم يستورد الـ module كاملًا، فلا يمكنه استعمال بقية أسمائه. وهذا
يسري على modules من تأليفك وعلى الـ modules القياسية. والـ module القياسي الذي لا يستورده أي ملف كاملًا
لا يُظهر إلا الأشياء المأخوذة منه، والـ module الذي يُقرأ فقط لأن module آخر يحتاجه لا يُظهر شيئًا:
أضف `import Nawa.Time;` لتستعمل `Time`.

جلسة الـ REPL مستثناة: لها أن تستعمل المكتبة القياسية كلها (عدا `FFI`) دون طلب. و`String` و`Console`
وسائر أسماء الـ modules الحاضرة دائمًا لا تحتاج إلى import.

وفي الجلسة يبقى الاسم المعطى بـ `as` (لـ module أو لشيء منفرد) للمدخلات التالية. وينتهي حين يعطي مُدخل
الاسم لشيء آخر، أو يصرّح به (`var` أو دالة أو نوع)، أو عند `:reset`. والمُدخل الذي لا يُترجم لا يترك
شيئًا. أما المُدخل الذي يُترجم ثم يفشل أثناء التشغيل فيُبقي أسماءه، كما يُبقي ما أنجزه.

## التمرير: `public import`

يمرّر الـ module شيئًا إلى من يستورده بـ `public import`:

```text
// shop/Api.nw
public import total from shop.Order;
public import { Rate as Vat } from shop.Order;
public import sqrt from Nawa.Math;
```

- يسمّي أشياء منفردة لا module كاملًا (فالـ modules الكاملة مشتركة أصلًا، انظر أدناه).
- والملف الذي يكتبه يستطيع استعمال هذه الأشياء أيضًا.
- و`import { total, Vat } from shop.Api;` و`import shop.Api;` كلاهما يصل إليها، وكذلك واجهة تمررها
  مرة أخرى. وحلقة `public import` خطأ.
- و`import shop.Api as api;` يعطي `api.total`. أما الـ static في class قياسي (مثل `sqrt`) فلا يُوصل إليه
  عبر الاسم المستعار: استورده باسمه.
- والـ `import` العادي لا يُمرَّر أبدًا.

## ما لم يُنفَّذ بعد

أسماء الـ module المستورد دون `as` مشتركة مع البرنامج كله كما كانت. والـ front end القديم (`--legacy-front`)، ومعه
الـ REPL الخاص به، يقرأ الأشكال القديمة فقط ولا يخفي شيئًا في جلسة الـ REPL.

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
