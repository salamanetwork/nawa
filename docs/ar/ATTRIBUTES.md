# Attributes

**الحالة:** نظام موحد معتمد كهدف. الأسماء والصيغة `@name` **مقترحة**. لا تنفيذ بعد. ‏`@` غير مستعملة في اللغة اليوم.

## الفئات

| الفئة | أمثلة | تغيّر معنى البرنامج؟ |
| --- | --- | --- |
| Diagnostic | `unused`، `suppress`، `deprecated`، `nodiscard` | لا: تحذيرات فقط |
| Optimization hint | `inline`، `noinline` | لا |
| ABI | `export` | تصدير رمز |
| Memory layout | `align`، `packed` | تخطيط native فقط |
| Semantic | `pure` | لا يُبنى عليها حذف قبل أن يتحقق منها المترجم |
| Decorators للمستخدم | | لاحقًا |

## قواعد

- attribute غير معروف خطأ، لا يُتجاهل.
- كل attribute تحدد أين توضع.
- ‏`suppress` لا يتجاوز type checking ولا memory safety ولا ownership.

## البداية المقترحة

`@unused` و `@deprecated` فقط: تحتاجان أولًا نظام **تحذيرات** (المترجم يعرف أخطاء فقط اليوم).

## قائمة التنفيذ

| البند | الحالة |
| --- | --- |
| تحذيرات في المترجم | غير موجودة |
| Parser لـ `@name` | غير منفذ |
| `unused`، `deprecated` | غير منفذ |
| الباقي | غير منفذ |
