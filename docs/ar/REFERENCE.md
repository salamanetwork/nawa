# مرجع اللغة

[English](../en/REFERENCE.md) | [العربية](REFERENCE.md)

قواعد اللغة كما تنفذها واجهة NAWA اليوم. هو وصف للتنفيذ لا مواصفة formal. الأمثلة في [الدليل](GUIDE.md)، وسلوك وقت التشغيل الذي يجب أن يتطابق فيه الـ back ends في [السلوك](SEMANTICS.md).

## 1. نص البرنامج

- الملفات UTF-8 وتنتهي بـ `.nw`.
- الـ comments: ‏`// حتى آخر السطر` و `/* بلوك */`.
- ‏`/// line` و `/** block */` هما [تعليقا توثيق](DOCUMENTATION-COMMENTS.md). وهما تعليقان لا يغيّران شيئًا
  في البرنامج.
- الـ statement تنتهي بـ `;` أو بنهاية سطرها ([الفاصلة الاختيارية](OPTIONAL-SEMICOLONS.md)).
- التراكيب الطويلة تمتد على عدة سطور كما في [دليل الأسلوب](NAWA-STYLE-GUIDE.md)، ولا يوجد رمز تكملة.
- البلوكات تنتهي بـ `end`.

### الأسماء

حروف (من أي لغة) وأرقام و `_`، ولا تبدأ برقم. حالة الأحرف مؤثرة. الاسم المنتهي بـ `!` هو macro (`echo!`).

### الكلمات المحجوزة

لا تُستعمل أسماءً:

```text
and as assert async await break case catch class const continue default define do else end
ensures enum false for function if implements import in inherits interface invariant is macro
match new not null of old open or override package private public record requires result return
self static struct super test then throw throws true try var when while
```

كلمات سياقية، لها معناها في موضع واحد وهي أسماء عادية في غيره:

```text
auto borrow defer each extend external immut init let move mut native owned params property
protected ref spawn take type unsafe
```

بعض المحجوزات (`async` و `await` و `package` و `default`) محفوظة للمستقبل.

### الثوابت المكتوبة

| النوع | أمثلة |
| --- | --- |
| `Int` | `42`، `1_000_000`، `0xFF`، `0b1010` |
| `Float` | `2.5` (أرقام على جانبي النقطة)، `1e3`، `1.5e10`، `2.7E-15`، `1.3e+100` |
| `Decimal` | `19.99d`، `3d` |
| `Char` | `'a'`، `'\n'`، `'\u{48}'` |
| `String` | `"a ${x} b"`، `r"C:\raw"`، و `"""` متعدد السطور `"""` |
| أخرى | `true`، `false`، `null` |
| المجموعات | `[1, 2]`، `["k": 1]`، `[:]`، `(1, "a")`، `[1..5]`، `[..a, 5]` |

الـ escapes: ‏`\n \t \r \0 \" \' \\ \$ \u{hex}`. وهي تعمل بالطريقة نفسها داخل كتلة النص `"""`؛ أما `\\u{48}` فيها فتبقى حروفًا
كما هي، والرقم الذي لا يقابل حرفًا خطأ ترجمة مع السطر والعمود.

الأعداد عند الحدود:

- الأُس هو `e` أو `E` ثم إشارة اختيارية ثم أرقام، ويعطي `Float`. والثابت الأكبر مما يحمله `Float` مرفوض،
  وكذلك الذي فيه أرقام غير 0 وكان سيصير 0. وتُحفظ القيم الـ subnormal. و `Decimal` لا يأخذ أُساً.
- ‏`-9223372036854775808` هي أصغر `Int`.
- العدد الأكبر من أكبر `Int`، حتى `18446744073709551615`، هو `UnsignedInteger64` (في الـ front end
  المكتوب بـ Nawa).
- ‏`Float(text)` تقرأ كل ما يُطبع به `Float`، بما فيه `inf` و `-inf` و `NaN` و `-0.0`. أما الصيغ الأخرى
  مثل `Infinity` أو `nan`، والنص الأكبر من اللازم، والنص الأصغر من أن يُفرَّق عن 0، فتعطي `null`.

## 2. العمليات

من الأضعف ربطًا إلى الأقوى:

| المستوى | العمليات | التجميع |
| --- | --- | --- |
| 1 | `\|>` | من اليسار |
| 2 | `or` | من اليسار |
| 3 | `and` | من اليسار |
| 4 | `not` | قبل القيمة |
| 5 | `== != < <= > >=` و `is` | واحدة فقط: `a < b < c` خطأ |
| 6 | `??` | من اليمين |
| 7 | `\|` | من اليسار |
| 8 | `^` | من اليسار |
| 9 | `&` | من اليسار |
| 10 | `<< >>` | من اليسار |
| 11 | `+ -` | من اليسار |
| 12 | `* / %` | من اليسار |
| 13 | `-x` و `~x` و `try` | قبل القيمة |
| 14 | `**` | من اليمين، و `-2 ** 2` تساوي `-4` |
| 15 | `.name` و `?.name` و `f(...)` و `a[...]` | من اليسار |

- الإسناد statement وليس تعبيرًا: `=` و `+= -= *= /= %= **= &= |= ^= <<= >>=`.
- ‏`and` و `or` لا يحسبان الطرف الأيمن إذا حسم الأيسر.
- الأطراف والـ arguments تُحسب من اليسار إلى اليمين.

`+x` هو `x` نفسه، ويعمل مع الأعداد فقط (`Int` و`ULong` و`Float` و`Decimal`)؛ ولا يستطيع الـ class تعريفه بعد.

## 3. الـ statements

‏`var` و `const` و `let` و `auto` و `mut` و `immut`، والإسناد، والنداء، و `if / else if / else`، و `while`، و `for ... in ... [step]`، و `break`، و `continue`، و `return`، و `match`، و `try / catch`، و `throw`، و `defer`، و `assert`، و `unsafe ... end`، و `borrow [mut] x as v ... end`، و `function` محلية.

الـ statements خارج أي دالة تكوّن `main`، وعندها لا يعرّف البرنامج `main` أيضًا.

## 4. النطاقات والأسماء والـ imports

- كل بلوك له نطاقه. تعريف داخلي قد يخفي خارجيًا بنفس الاسم.
- المتغير مرئي من تعريفه إلى نهاية بلوكه.
- ‏classes ودوال الملف تُستعمل قبل ظهورها.
- لا overloading: دالتان أو عضوان باسم واحد خطأ.
- داخل method، النداء `f()` بلا شيء قبله يقصد الدالة العامة `f`، وأعضاء الكائن عبر `self.`. والمتغير المحلي الذي يحمل دالة يخفي دالة عامة بنفس الاسم.
- ‏`import Nawa.IO;` تحمّل وحدة مكتبة، و `import shop.Order;` تحمّل `shop/Order.nw` نسبة للملف الرئيسي، و `as name` تعطيه اسمًا خاصًا.

كلمة `private` قبل تعريف في المستوى الأعلى تبقي اسمه في ملفه: [التعريفات الخاصة](VISIBILITY.md).

## 5. الأنواع

| المجموعة | الأنواع |
| --- | --- |
| أساسية | `Int` (64 بت بإشارة)، `Float` ‏(64 بت)، `Bool`، `Char` (‏Unicode scalar)، `String`، `Decimal` |
| محددة الحجم | `Byte` و `Int8` و `Short` و `Word` و `Int32` و `UnsignedInteger32` و `UnsignedInteger64` و `Float32` و[غيرها](GUIDE.md#24-باقي-الأنواع) |
| مجموعات | `Array of T`، `Array of T[sizes]`، `List`، `Map of (K, V)`، `Set of T`، `Tuple of (A, B)` |
| المستخدم | `class` و `record` و `struct` و `interface` و `enum` |
| دوال | `function(A, B) as R` |
| خاصة | `Any` و `T?` و `Void` |
| الذاكرة | `OwnedBuffer of T` و `View of T` و `MutableView of T`، و `Pointer` و `RawPointer` و `Slice` و `ForeignSlice` و `Nawa.FFI` (‏native فقط) |

- **ثابتة وقوية:** لكل متغير نوع واحد معروف وقت الترجمة.
- **لا تحويل ضمنيًا.** ‏`Int` لا يتحول إلى `Float`. اكتب `Float(x)` أو `Int(x)` أو `String(x)` أو `Decimal(x)`. الاستثناءات: `Int` يعمل مع `Decimal` في الحساب، والقيمة تصلح حيث يُنتظر نوع أوسع (`T` في `T?` أو `Any`، و class في أبيها أو واجهتها).
- ‏`Int(text)` و `Float(text)` يعطيان `null` لو النص ليس رقمًا.
- ‏**Any** يحمل أي قيمة، وإخراجها يحتاج `is` التي تضيّق النوع.
- **Nullable:** ‏`T?` وحده يقبل `null`، والفحص يضيّق المتغيرات المحلية والمعاملات.
- **الاستنتاج:** ‏`var` و `const` و `let` و `auto` تأخذ النوع من القيمة، انظر [المتغيرات](VARIABLE-SYSTEM.md).
- ‏**Unknown** ليس نوعًا ولا قيمة: علامة "لا قيمة بعد" وقت الترجمة.
- **فحوص وقت التشغيل:** ‏overflow الأعداد الصحيحة، والقسمة على صفر، وعدد الـ shift، وحدود الـ index، ومدى الأنواع المحددة، والعقود. توقف البرنامج ولا تُمسك.
- **Generics** تُصنع منها نسخة لكل مجموعة أنواع. القيود: `as Comparable` و `as Number` و `as Iterable` و `as Stringifiable` أو class أو interface، وتُجمع بـ `and`.

```nawa
function main() as Void
    var a as Float = 1;
end
```

```error
expected Float, found Int
```

## 6. المتغيرات

| الصيغة | إعادة الإسناد | النوع |
| --- | --- | --- |
| `var x = v;` | نعم | من القيمة أو مكتوب |
| `const X = v;` | لا | قيمة واحدة ثابتة، لا مجموعة |
| `let x` و `immut x` | مرة واحدة، الآن أو لاحقًا | من القيمة أو أول إسناد أو مكتوب |
| `auto x` | نعم | من أول إسناد |
| `mut x` | نعم | `Any` إن لم يُكتب |

‏`let` و `const` يقيدان **الربط** لا الـ object الذي يشير إليه. قراءة متغير قد لا تكون له قيمة خطأ ترجمة. القواعد كاملة: [المتغيرات](VARIABLE-SYSTEM.md).

```nawa
import Nawa.IO;

let limit;
if 2 > 1 then
    limit = 10;
else
    limit = 20;
end
let items as Array of Int = [1];
items.add(limit);
echo! items;
```

```text
[1, 10]
```

## 7. الدوال

```nawa fragment
function name of T(a as Int, b as String = "x", params rest as Array of T) as Int throws SomeError
    requires a > 0
    ensures result >= 0
    ...
end
```

- المعاملات تُمرَّر بالقيمة، وقيمة الـ objects والمجموعات مرجع.
- يمكن تسمية الـ arguments (‏`f(b = "y", a = 1)`). المعاملات ذات القيم الافتراضية في الآخر، وتُحسب القيم عند النداء.
- ‏`mut` و `immut` و `by value` و `by reference` / `ref`: انظر [المعاملات](PARAMETER-SYSTEM.md).
- ‏`take` و `borrow` / `borrow mut` تمرر الـ buffers المملوكة: انظر [الملكية](OWNERSHIP.md).
- ‏`extend String` و `extend Array of T` تضيف دوال لهذه الأنواع، و `extend function` [تجريبية](FUNCTION-EXTENSIONS.md). ‏`base(...)` تنادي الدالة الممتدة.
- الرؤية: أعضاء الـ class ‏`public` أو `private` أو `protected`، والأسماء العليا كلها مرئية لمن يستورد الملف.
- لا overloading.

## 8. الكائنات

| البنية | ملاحظات |
| --- | --- |
| `class` | حقول و methods و constructor (دالة باسم الـ class ترجع `Self`) وأعضاء `static` و properties |
| الوراثة | أب واحد معلّم `open`، والـ methods ‏`open` و `override`، و `super` |
| `interface` | أكثر من واحدة للـ class، وقد ترث، ولها أجسام افتراضية وعقود |
| `abstract class` | لا يُصنع منها object |
| `record` | حقوله تُعطى مرة، ويقارن ويطبع بالقيمة |
| `struct` | مثل record، والمتغير الحامل له يغير حقلًا (value semantics) |
| `enum` | قيم بسيطة (`as` نوع) أو حالات ببيانات |
| التغليف | الحقول تُكتب عبر `self` أو property فقط |

## 9. التحكم في المسار

‏`if`، و `while`، و `for` على مدى أو مصفوفة أو map أو channel، و `match` (جملة أو تعبير، ويجب أن يكون شاملًا)، و `break`، و `continue`، و `return`، و `throw` / `try` / `catch`، و `defer` (تعمل عند نهاية البلوك على كل مخرج عادي أو استثنائي، والأخيرة أولًا، ولا تعمل مع أخطاء التشغيل القاتلة). لا يوجد `goto` ولا `break` بعلامة ولا عامل ثلاثي: استعمل `match`.

## 10. العقود

‏`requires`، و `ensures` (مع `result` و `old(...)`)، و `invariant`، و `assert`. العقد المكسور خطأ قاتل. العقود تُفحص في كل بناء ولا يوجد مفتاح لإزالتها. ‏`requires`/`ensures` غير مسموحة بعد على الدوال التي تملك أو تستعير buffers.

## 11. الـ attributes والتشخيص

‏`@unused` و `@deprecated("message")` و `@suppress(...)`، و `nawa --warnings` و `--warnings-as-errors`. انظر [Attributes](ATTRIBUTES.md).

## 12. حدود الـ REPL

إدخال لاحق لا يعيد تعريف اسم. "الإسناد مرة" (`let`) لا يُتذكر بين الإدخالات. ‏`owned` تعمل داخل الدوال فقط. انظر [تصميم الـ REPL](REPL-DESIGN.md).

السطر الفارغ يتخلى عن مدخل غير مكتمل، إلا داخل نص `"""` أو تعليق `/*` مفتوح فهو جزء من النص. و `:cancel`
وحدها في سطر تلغي المدخل غير المكتمل؛ وداخل نص أو تعليق اكتب `::cancel` لسطر يقرأ `:cancel`.
