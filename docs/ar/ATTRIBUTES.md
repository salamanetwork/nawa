# Attributes والتحذيرات

[English](../en/ATTRIBUTES.md) | [العربية](ATTRIBUTES.md)

**الحالة:** نظام التحذيرات و `@unused` و `@deprecated` و `@suppress` **منفذ** في واجهة Nawa (30 ديسمبر 2026). الباقي غير منفذ.

## التحذيرات

مقفولة افتراضيًا، فلا يتغير شيء في build كان ناجحًا:

```text
nawa --warnings program.nw
nawa --warnings build program.nw -o program
nawa --warnings-as-errors program.nw
```

أو متغير البيئة `NAWA_WARNINGS=1` (أو `error`).

| الكود | التصنيف | المعنى |
| --- | --- | --- |
| NW001 | `unused` | متغير محلي (`var` أو `const` أو `let` أو `auto` أو `mut` أو `immut`) لا يُقرأ |
| NW002 | `deprecated` | نداء دالة `@deprecated` |

الشكل: `file:line:column: warning: [NW001] message`. اسم يبدأ بـ `_` لا يُحذَّر منه. لا يُحذف أي كود: `var x = readSensor();` تنادي الدالة كما هي.

## Attributes

| الصيغة | توضع قبل | الأثر |
| --- | --- | --- |
| `@unused` | statement أو دالة خارج الـ class | يسكت `unused` |
| `@suppress(unused, deprecated)` | statement أو دالة خارج الـ class | يسكت المذكور |
| `@deprecated` أو `@deprecated("use add")` | دالة خارج الـ class | كل نداء لها يعطي NW002 |
| `@export` أو `@export("c_name")` | دالة عليا | يقدر C يناديها في [مكتبة](EXPORTS-RFC.md)؛ وخطأ في أي بناء آخر |

- attribute أو تصنيف غير معروف خطأ.
- ‏`suppress` يسكت التحذيرات فقط، لا يتجاوز أي خطأ (أنواع، definite assignment، ملكية، ذاكرة).

## حدود الإصدار الأول

- لا attributes على methods أو classes أو fields أو معاملات.
- `@deprecated` لا يغطي نداء method، ولا أخذ الدالة كقيمة.
- لا تحذير للمعاملات ولا للـ imports غير المستعملة.

## غير منفذ

| الفئة | أمثلة |
| --- | --- |
| Diagnostic | `nodiscard` |
| Optimization hint | `inline`، `noinline` |
| Memory layout | `align`، `packed` |
| Semantic | `pure` (لا يُبنى عليها حذف قبل أن يتحقق منها المترجم) |
