# دليل لغة Nawa

[English](../en/GUIDE.md) | [العربية](GUIDE.md)

كل مثال هنا برنامج كامل. احفظه في ملف `x.nw` وشغّله بـ `nawa x.nw` (أو `cargo run -- x.nw`). التثبيت في [البداية](GETTING-STARTED.md).
الأمثلة دي بتتشغّل كلها مع `cargo test`، والناتج المكتوب تحت كل مثال بيتقارن بالناتج الحقيقي.

يمكن كسر السطور الطويلة في أي موضع تقريبًا: انظر [دليل الأسلوب](NAWA-STYLE-GUIDE.md).

## المحتويات

1. [البداية](#1-البداية)
2. [المتغيرات والأنواع](#2-المتغيرات-والأنواع)
3. [الشروط والتكرار](#3-الشروط-والتكرار)
4. [الدوال](#4-الدوال)
5. [أمان null](#5-أمان-null)
6. [الـ classes](#6-الـ-classes)
7. [العقود](#7-العقود)
8. [الوراثة والواجهات](#8-الوراثة-والواجهات)
9. [enum و match](#9-enum-و-match)
10. [record](#10-record)
11. [المجموعات](#11-المجموعات)
12. [Any و is](#12-any-و-is)
13. [Generics](#13-generics)
14. [الدوال كقيم](#14-الدوال-كقيم)
15. [الأخطاء](#15-الأخطاء)
16. [extend](#16-extend)
17. [macros](#17-macros)
18. [المكتبة القياسية](#18-المكتبة-القياسية)
19. [تقسيم البرنامج على ملفات](#19-تقسيم-البرنامج-على-ملفات)
20. [الاختبارات](#20-الاختبارات)
21. [الأوامر](#21-الأوامر)
22. [النصوص](#22-النصوص)
23. [الأرقام و Decimal](#23-الأرقام-و-decimal)
24. [باقي الأنواع](#24-باقي-الأنواع)
25. [المهام والقنوات](#25-المهام-والقنوات)
26. [حدود اللغة حاليًا](#26-حدود-اللغة-حاليا)

## 1. البداية

البرنامج بيبدأ من `main`. و`echo!` بتطبع سطر، وهي جاية من `Nawa.IO`.

```nawa
import Nawa.IO;

function main(args as Array of String) as Void
    echo! "Hello";
end
```

```text
Hello
```

## 2. المتغيرات والأنواع

النوع بيتستنتج من القيمة، أو تكتبه بـ `as`. الأنواع الأساسية: `Int` و`Float` و`Bool` و`Char` و`String`.
`const` قيمة ما بتتغيرش. و`${...}` بتحط قيمة جوه النص.

```nawa
import Nawa.IO;

const LIMIT = 10;

function main(args as Array of String) as Void
    var count = 3;
    var price as Float = 2.5;
    count += LIMIT;
    echo! "count ${count}, price ${price}";
    echo! Int("42") ?? 0;
    echo! Int("abc") ?? -1;
    echo! "total: " + String(count * 2);
end
```

```text
count 13, price 2.5
42
-1
total: 26
```

`Int(...)` و`Float(...)` بيرجّعوا `null` لو النص مش رقم.

## 3. الشروط والتكرار

المقارنة والمنطق: `== != < <= > >=` و`and` و`or` و`not`.
`1..3` بتشمل 3، و`0..<3` ما بتشملش 3.

```nawa
import Nawa.IO;

function main(args as Array of String) as Void
    for i in 1..3 do
        if i == 1 then
            echo! "one";
        else if i == 2 then
            echo! "two";
        else
            echo! "more";
        end
    end

    var n = 0;
    while true do
        n += 1;
        if n < 3 then
            continue;
        end
        break;
    end
    echo! n;
end
```

```text
one
two
more
3
```

### range كمصفوفة، وبخطوة، وحروف

`[1..5]` مصفوفة من 1 لـ 5، و `[1..<5]` من غير الـ 5. و `step` بتحدد الخطوة، ولو سالبة بتعد
بالعكس. من غير `step` سالبة، `10..1` فاضية. وينفع تعد بالحروف، وكمان في `match`.

```nawa
import Nawa.IO;

echo! [1..5];
echo! [0, 1..<4, 9];
echo! ['a'..'e' step 2];
for i in 10..1 step -4 do
    echo! i;
end
var c = 'q';
echo! match c
    case 'a'..'z' => "lower";
    else => "other";
end;
```

```text
[1, 2, 3, 4, 5]
[0, 1, 2, 3, 9]
[a, c, e]
10
6
2
lower
```

خطوة قيمتها 0 خطأ وقت التشغيل.

**انتبه:** `else if` تبقى سلسلة واحدة ليها `end` واحدة لما الكلمتين يكونوا **في نفس السطر**. ولو كتبت `if` في سطر جديد بعد `else`، تبقى `if` عادية جوه الـ `else` وليها `end` خاصة بيها:

```nawa
import Nawa.IO;

var n = 0;
if n > 0 then
    echo! "positive";
else
    if n < 0 then
        echo! "negative";
    end
    echo! "not positive";
end
```
```text
not positive
```

## 4. الدوال

الباراميتر ممكن يبقى له قيمة افتراضية، وممكن تمرره باسمه.

```nawa
import Nawa.IO;

function greet(name as String, greeting as String = "Hello") as String
    return "${greeting} ${name}";
end

function main(args as Array of String) as Void
    echo! greet("Ahmed");
    echo! greet(name = "Salama", greeting = "Good morning");
end
```

```text
Hello Ahmed
Good morning Salama
```

## 5. أمان null

النوع العادي ما يقبلش `null`. اللي يقبله هو `T?`، ولازم تتأكد منه قبل الاستخدام.
`??` بتدي قيمة بديلة، و`?.` بتستخدم القيمة بس لو مش `null`.

```nawa
import Nawa.IO;

function hello(name as String?) as String
    if name == null then
        return "hello, stranger";
    end
    return "hello, " + name;
end

function main(args as Array of String) as Void
    var nothing as String? = null;
    echo! hello(nothing);
    echo! hello("Nawa");
    echo! nothing ?? "empty";
    echo! nothing?.length ?? 0;
end
```

```text
hello, stranger
hello, Nawa
empty
0
```

الفحص بيضيّق نوع المتغيرات المحلية والباراميترات بس. الحقل لازم تحطه في متغير الأول.

## 6. الـ classes

الحقول بتتغير من خلال `self` بس. الـ constructor دالة باسم الـ class ونوعها `Self`.

```nawa
import Nawa.IO;

class Counter
    private
        var value as Int = 0;
    end

    public
        static var made as Int = 0;

        function Counter() as Self
            Counter.made += 1;
        end

        function add(step as Int = 1) as Void
            self.value += step;
        end

        function current() as Int
            return self.value;
        end

        static function howMany() as Int
            return Counter.made;
        end
    end
end

function main(args as Array of String) as Void
    var a = new Counter();
    a.add();
    a.add(5);
    var b = new Counter();
    echo! a.current();
    echo! b.current();
    echo! Counter.howMany();
end
```

```text
6
0
2
```

## 7. العقود

- `requires`: شرط لازم يتحقق قبل الدالة.
- `ensures`: شرط لازم يتحقق لما الدالة ترجع عادي. `result` هي القيمة الراجعة، و`old(x)` هي قيمة `x` قبل الدالة.
- `invariant`: شرط على الـ object بيتفحص بعد إنشائه، وعند كل استدعاء من براه، حتى لو الدالة خرجت بخطأ.

لو عقد اتكسر، البرنامج بيقف. ده مش خطأ تمسكه بـ `catch`، لأنه معناه إن في غلطة في الكود.

```nawa
import Nawa.IO;

class Account
    invariant self.balance >= 0

    private
        var balance as Int = 0;
    end

    public
        function deposit(value as Int) as Void
            requires value > 0
            ensures self.balance == old(self.balance) + value

            self.balance += value;
        end

        function withdraw(value as Int) as Int
            ensures result >= 0

            self.balance -= value;
            return self.balance;
        end
    end
end

function main(args as Array of String) as Void
    var account = new Account();
    account.deposit(100);
    echo! account.withdraw(30);
    account.deposit(-5);
end
```

```error
'requires' contract failed
```

## 8. الوراثة والواجهات

الـ class والـ method مقفولين إلا لو كتبت `open`، وتغيير الـ method بيتكتب `override`.
الوراثة من class واحد، و`implements` لأي عدد من الواجهات.

```nawa
import Nawa.IO;

interface Speaker
    function speak() as String;
end

open class Animal implements Speaker
    public
        open function speak() as String
            return "...";
        end
    end
end

class Dog inherits Animal
    public
        override function speak() as String
            return "woof " + super.speak();
        end
    end
end

function main(args as Array of String) as Void
    var animals as Array of Speaker = [new Animal(), new Dog()];
    for a in animals do
        echo! a.speak();
    end
end
```

```text
...
woof ...
```

### وراثة الواجهات ودوال ليها جسم

الواجهة ممكن ترث واجهة أو أكتر، وممكن دالة فيها يبقى ليها جسم. الـ class اللي ما كتبتش
الدالة بتاخد الجسم ده، واللي كتبتها بتاعتها هي اللي تشتغل. الجسم بيشوف دوال الواجهة بس.

```nawa
import Nawa.IO;

interface Named
    function name() as String;
    function hello() as String
        return "hello ${self.name()}";
    end
end

interface Priced
    function total(count as Int) as Int
        requires count > 0;
end

interface Product inherits Named, Priced
end

class Pen implements Product
    public
        function name() as String
            return "pen";
        end
        function total(count as Int) as Int
            return 3 * count;
        end
    end
end

function main(args as Array of String) as Void
    var pen as Product = new Pen();
    echo! pen.hello();
    echo! pen.total(4);
end
```

```text
hello pen
12
```

- `requires` و`ensures` المكتوبين في الواجهة بيلزموا **كل** class ينفذها.
- لو واجهتين ادّوا نفس الدالة بجسمين مختلفين، لازم تكتبها بإيدك.

### abstract

`abstract class` ما يتعملش منها `new`. والدالة الـ `abstract` من غير جسم، وكل ابن يتعمل منه
object لازم يكتبها بـ `override`.

```nawa
import Nawa.IO;

abstract class Shape
    public
        abstract function area() as Int;
        function describe() as String
            return "area ${self.area()}";
        end
    end
end

class Square inherits Shape
    public
        override function area() as Int
            return 16;
        end
    end
end

function main(args as Array of String) as Void
    var shape as Shape = new Square();
    echo! shape.describe();
end
```

```text
area 16
```

## 9. enum و match

`match` تعبير بيرجّع قيمة. بتقبل قيم، ومدى، وأكتر من قيمة، وشرط `when`.
ولازم تغطي كل الحالات، إما بـ `else` أو بكل قيم الـ `enum`.

```nawa
import Nawa.IO;

enum Level as String
    define Low as "low";
    define High as "high";
end

function grade(score as Int, bonus as Bool) as String
    return match score
        case 100 => "full";
        case 0, 1 => "almost nothing";
        case 45..49 when bonus => "passed with bonus";
        case 50..99 => "passed";
        else => "failed";
    end;
end

function main(args as Array of String) as Void
    echo! grade(100, false);
    echo! grade(47, true);
    echo! grade(47, false);

    var level = Level.High;
    var priority = match level
        case Level.Low => 1;
        case Level.High => 10;
    end;
    echo! "${level}: ${priority}";
end
```

```text
full
passed with bonus
failed
high: 10
```

`Name.from(value)` بتحوّل قيمة لعضو في الـ `enum`، وبترجّع `null` لو مفيش عضو بالقيمة دي.

```nawa
import Nawa.IO;

enum Kind as String
    define In as "in";
    define Out as "out";
end

function main(args as Array of String) as Void
    echo! Kind.from("out") ?? Kind.In;
    echo! Kind.from("up") == null;
end
```

```text
out
true
```

### enum بحالات ليها بيانات

`enum` من غير `as` حالاته ممكن تشيل بيانات. كل حالة قيمة ثابتة زي الـ `record`،
وبتتعمل بـ `Shape.Circle(2.0)`.

```nawa
import Nawa.IO;

enum Shape
    define Circle(radius as Float);
    define Rect(width as Float, height as Float);
    define Empty;

    function area() as Float
        return match self
            case Circle(r) => 3.0 * r * r;
            case Rect(w, h) => w * h;
            case Empty => 0.0;
        end;
    end
end

function main() as Void
    for shape in [Shape.Circle(1.0), Shape.Rect(2.0, 3.0), Shape.Empty] do
        match shape
            case Rect(w, _) when w > 1.0 then
                echo! "wide: ${shape.area()}";
            case Circle(radius) then
                echo! "circle ${radius}";
            else
                echo! shape;
        end
    end
end
```

```text
circle 1.0
wide: 6.0
Shape.Empty()
```

- `match` كمان جملة: كل حالة `case ... then` وبعدها أي عدد من الجمل، وتنتهي بـ `end`.
- `case Circle(r)` بتفك البيانات في أسماء بالترتيب، و`_` بتتجاهل الخانة.
- الحالة اللي بتسمي بيانات لازم تكون لوحدها، من غير `,`.
- لازم تغطي كل الحالات، أو تكتب `else`. الأفضل تكتب الحالات كلها: لما تضيف حالة جديدة
  المترجم يقولك كل الأماكن اللي ناقصاها.
- ممكن يكون عام: `enum Tree of T`. ولما مفيش قيمة تحدد `T` (زي `Tree.Leaf`) لازم النوع يتكتب.

### property و protected

`property` شكلها من برّه زي الحقل، وجواها `get` و `set`. كلمة `field` هي القيمة اللي الـ
property محتفظة بيها، و `value` هي القيمة الجديدة.

- `property name as String = "";` قراءة وكتابة.
- `property name as String private set;` (أو `protected set`) قراءة من برّه بس.
- `property id as Int init;` بتاخد قيمتها في الـ constructor بس.
- ممكن `get` لوحدها أو `set` لوحدها، وممكن `open property` و `override property`.

`protected` زي `private`، بس الأبناء يشوفوها.

```nawa
import Nawa.IO;

class Account
    public
        property owner as String private set;
        property balance as Int = 0
            get
                return field;
            end
            set
                requires value >= 0
                field = value;
            end
        end

        function Account(owner as String) as Self
            self.owner = owner;
        end
    end
end

function main() as Void
    var account = new Account("Sara");
    account.balance = 10;
    account.balance += 5;
    echo! "${account.owner} ${account.balance}";
end
```

```text
Sara 15
```

### primary constructor و static class و class في مكانه

```nawa
import Nawa.IO;

interface Speaker
    function speak() as String;
end

class Rect(width as Int, height as Int = 1)
    public
        property area as Int
            get
                return self.width * self.height;
            end
        end
    end
end

static class Maths
    public
        static function twice(n as Int) as Int
            return n * 2;
        end
    end
end

function main() as Void
    echo! new Rect(3, 4).area;
    echo! Maths.twice(21);
    var who = "Nawa";
    var speaker = new class(name as String = who) implements Speaker
        public
            function speak() as String
                return "hello from ${self.name}";
            end
        end
    end;
    echo! speaker.speak();
end
```

```text
12
42
hello from Nawa
```

الـ class اللي في مكانه ما بيشوفش متغيرات الدالة؛ القيم اللي محتاجها بتديهالوا بين القوسين.

### أنماط في match

غير القيم والمدى، `case` ممكن يسأل سؤال: مقارنة (`< 0`، `!= 3`)، و `and` و `or` و `not`،
وشكل object (`{x: 0, y: > 5}`)، وشكل قايمة (`[1, _, ..]` و `_` يعني أي عنصر و `..` أي عدد).

```nawa
import Nawa.IO;

function describe(numbers as Array of Int) as String
    return match numbers
        case [] => "empty";
        case [_] => "one";
        case [1, .., > 3] => "from 1 to big";
        else => "other";
    end;
end

function main() as Void
    echo! describe([]);
    echo! describe([1, 5, 9]);
    var age = 30;
    match age
        case < 0, > 130 then echo! "?";
        case >= 18 and < 60 then echo! "adult";
        else echo! "other";
    end
end
```

```text
empty
from 1 to big
adult
```

## 10. record

نوع بيانات حقوله بتتحدد مرة واحدة، وبيتقارن ويتطبع بالقيمة.

```nawa
import Nawa.IO;

record Point(x as Int, y as Int);

function main(args as Array of String) as Void
    var a = new Point(1, 2);
    var b = new Point(1, 2);
    echo! a;
    echo! a == b;
    echo! a.x + b.y;
end
```

```text
Point(x: 1, y: 2)
true
3
```

### struct

`struct` زي `record` (مقارنة وطباعة بالقيمة، و`invariant`، وmethods)، وزيادة عليه إن المتغير
اللي شايلها يقدر يغيّر حقل. التغيير بيخص المتغير ده بس: أي نسخة تانية ما بتتأثرش.

```nawa
import Nawa.IO;

struct Point(x as Int, y as Int);

function lifted(point as Point) as Point
    point.y = 100;
    return point;
end

function main() as Void
    var a = new Point(1, 2);
    var b = a;
    b.x = 9;
    echo! a;
    echo! b;
    echo! lifted(a);
    echo! a;
end
```

```text
Point(x: 1, y: 2)
Point(x: 9, y: 2)
Point(x: 1, y: 100)
Point(x: 1, y: 2)
```

- التغيير من خلال متغير اسمه لوحده: `a.x = 1`. لحقل جوه struct تانية أو عنصر في مصفوفة: خد
  نسخة، غيّرها، وحطها مكانها.
- methods الـ struct ما بتغيّرهاش: `var next = self; next.x = 1; return next;`.
- حاليا كل تعديل بيعمل نسخة على الـ heap. تخزينها في مكانها من غير GC تحسين سرعة لسه ما
  اتعملش، وما بيغيّرش سلوك أي برنامج.

## 11. المجموعات

| النوع | بيشيل إيه |
|---|---|
| `Array of T` | عناصر من نوع واحد |
| `List` | أنواع مختلفة، وليست جوه ليست |
| `Tuple of (A, B)` | عدد ثابت من القيم، وما بيتغيرش |
| `Map of (K, V)` | مفتاح وقيمة |

```nawa
import Nawa.IO;

function main(args as Array of String) as Void
    var numbers = [3, 1, 2];
    numbers.add(5);
    numbers.sort();
    var last = numbers.removeAt(3);
    echo! "${numbers.length} ${numbers[0]} ${last}";

    var mixed as List = [1, "two", [3, true]];
    echo! mixed.length;

    var (name, age) = ("Ahmed", 40);
    echo! "${name} ${age}";

    var stock as Map of (String, Int) = ["router": 3];
    stock["switch"] = 7;
    echo! stock["router"] ?? 0;
    echo! stock["cable"] ?? 0;
    echo! stock.has("switch");
    for key in stock.keys() do
        echo! key;
    end
end
```

```text
3 1 5
3
Ahmed 40
3
0
true
router
switch
```

`Map` الفاضية بتتكتب `[:]`. و`m[key]` بترجّع `null` لو المفتاح مش موجود.

`echo!` و`${...}` بيطبعوا المجموعات كلها، وجوه `${...}` ينفع تكتب نصوص:

```nawa
import Nawa.IO;

function main(args as Array of String) as Void
    var names = ["a", "b"];
    echo! names;
    echo! ["router": 3];
    echo! "${(1, "two")} ${names.join("-")}";
end
```

```text
[a, b]
[router: 3]
(1, two) a-b
```

## 12. Any و is

`Any` بيقبل أي قيمة، و`is` بيفحص النوع ويضيّقه.

```nawa
import Nawa.IO;

function describe(value as Any) as String
    if value is Int then
        return "number ${value + 1}";
    end
    if value is String then
        return "text of ${value.length}";
    end
    return "other";
end

function main(args as Array of String) as Void
    echo! describe(4);
    echo! describe("four");
    echo! describe(true);
end
```

```text
number 5
text of 4
other
```

## 13. Generics

```nawa
import Nawa.IO;

class Stack of T
    private
        var items as Array of T = [];
    end
    public
        function push(item as T) as Void
            self.items.add(item);
        end
        function pop() as T
            requires self.items.length > 0

            return self.items.removeAt(self.items.length - 1);
        end
    end
end

function first of T(items as Array of T) as T
    return items[0];
end

function main(args as Array of String) as Void
    var stack = new Stack of String();
    stack.push("a");
    stack.push("b");
    echo! stack.pop();
    echo! first([7, 8]);
end
```

```text
b
7
```

### methods عامة

الـ method ممكن يبقى ليها أسماء أنواع خاصة بيها، غير بتاعة الـ class، ونوعها بيتعرف من
المعاملات. وكل استدعاء بأنواع جديدة بياخد نسخته، فما ينفعش تبقى `open` أو `override`
أو جزء من `interface`.

### دوال عامة بتعمل class عام

دالة بتكتب `Box of T` جواها لازم تتنادى بالنوع: `boxed of Int(5)`. ودي المترجم بيفحصها
مع كل نوع بتتنادى بيه، فالدالة اللي محدش بيناديها ما بتتفحصش.

```nawa
import Nawa.IO;

class Box of T
    public
        var item as T? = null;

        function put(value as T) as Void
            self.item = value;
        end

        function changed of U(change as function(T) as U, fallback as U) as U
            var item = self.item;
            if item == null then
                return fallback;
            end
            return change(item);
        end
    end
end

function boxed of T(value as T) as Box of T
    var box = new Box of T();
    box.put(value);
    return box;
end

function main() as Void
    var number = boxed of Int(5);
    echo! number.changed(function(x as Int) => "number ${x}", "nothing");
end
```

```text
number 5
```

### شروط على T

`of T as Comparable` (أرقام ونصوص وحروف، تتقارن بـ `<`)، و `of T as Number` (تتحسب)،
و `of T as Name` لـ class أو interface. بيتعمل نسخة لكل نوع.

```nawa
import Nawa.IO;

function biggest of T as Comparable(a as T, b as T) as T
    if a > b then
        return a;
    end
    return b;
end

echo! biggest(3, 9);
echo! biggest("pear", "apple");
```

```text
9
pear
```

## 14. الدوال كقيم

`function(x as Int) => x * 2` دالة من غير اسم، ونوعها `function(Int) as Int`.
لو بتقرا متغير من اللي حواليها بتاخد **نسخة** منه وقت ما تتعمل. ولو بتغيّره، المتغير بيبقى
مشترك بينها وبين الدالة اللي هي جواها (متغيرات `var` والباراميترات، مش متغير الـ `for`).

```nawa
import Nawa.IO;

function apply(items as Array of Int, change as function(Int) as Int) as Int
    var total = 0;
    for item in items do
        total += change(item);
    end
    return total;
end

function main(args as Array of String) as Void
    var factor = 10;
    var times = function(x as Int) => x * factor;
    echo! apply([1, 2, 3], times);
end
```

```text
60
```

### دالة جوه دالة

```nawa
import Nawa.IO;

function sum(numbers as Array of Int) as Int
    var total = 0;
    function take(i as Int)
        if i < numbers.length then
            total += numbers[i];
            take(i + 1);
        end
    end
    take(0);
    return total;
end

echo! sum([1, 2, 3]);
```

```text
6
```

الدالة المحلية ليها متغيرات اللي حواليها، وتقدر تنادي نفسها، بس من غير `of` و `throws`
و `requires` وقيم افتراضية.

### تمرير القيم: `|>` و compose

`x |> f(y)` هي `f(x, y)`. و `compose(f, g)` دالة بتعمل `f` وبعدين `g`.
دالة من غير `as` ما بترجعش حاجة.

```nawa
import Nawa.IO;

function twice(x as Int) as Int
    return x * 2;
end

function add(a as Int, b as Int) as Int
    return a + b;
end

function show(x as Int)
    echo! x;
end

5 |> twice |> add(1) |> show;
var both = compose(twice, function(x) => "<${x}>");
echo! both(4);
```

```text
11
<8>
```

### Event

```nawa
import Nawa.IO;
import Nawa.Event;

var saved = new Event of String();
var number = saved.add(function(name as String)
    echo! "saved ${name}";
end);
saved.emit("a.txt");
saved.remove(number);
saved.emit("b.txt");
```

```text
saved a.txt
```

### باراميترات من غير نوع

دالة برا الـ class ممكن ما تكتبش نوع الباراميتر. المترجم بياخده من كل نداء، ويعمل نسخة لكل
مجموعة أنواع ويفحصها، فالغلط بيطلع وقت الترجمة. ونوع الرجوع بيتعرف من أول `return`.

```nawa
import Nawa.IO;

function add(a, b)
    return a + b;
end

echo! add(1, 2);
echo! add("a", "b");
```

```text
3
ab
```

- دالة بتنادي نفسها لازم تكتب نوع رجوعها.
- ما تتبعتش كقيمة (`var f = add;`) لأن مالهاش نوع واحد.
- دالة محدش بيناديها ما بتتفحصش.
- الـ `function(a, b)` اللي من غير اسم بتاخد الأنواع من المكان اللي بياخدها، مش من النداء.

## 15. الأخطاء

`throw` بترمي `Error` أو نوع وارث منه. الدالة اللي ممكن يخرج منها خطأ لازم تتكتب `throws`.

- `throws Empty` أو `throws Empty, Other` بتحدد الأنواع، وكل نوع بيشمل الأنواع الوارثة منه.
- `throws` لوحدها معناها أي `Error`.
- المترجم بيتأكد إن كل خطأ معلن إما ممسوك بـ `catch` أو معلن تاني.
- أسماء الأخطاء لازم تكون على **نفس سطر** `throws`.

```nawa
import Nawa.IO;

class Empty inherits Error
    public
        function Empty() as Self
            super("nothing to share");
        end
    end
end

function share(total as Int, people as Int) as Int throws Empty, Error
    if total == 0 then
        throw new Empty();
    end
    if people == 0 then
        throw new Error("no people");
    end
    return total / people;
end

function main(args as Array of String) as Void
    for people in [2, 0] do
        try
            echo! share(10, people);
        catch e as Empty
            echo! "empty: ${e.message}";
        catch e as Error
            echo! "error: ${e.message}";
        end
    end
end
```

```text
5
error: no people
```

أخطاء التشغيل، زي القسمة على صفر أو index غلط، مش `Error` وبتوقف البرنامج.

### defer

`defer` بتأجل جملة لحد ما الـ block اللي هي فيه يخلص، بأي طريقة: النهاية، أو `return` أو
`break` أو `continue`، أو خطأ خارج منه. آخر واحدة تتنفذ الأول.

```nawa
import Nawa.IO;

function work() as Void throws
    defer echo! "closed";
    echo! "opened";
    defer echo! "saved";
    throw new Error("disk is full");
end

function main() as Void
    try
        work();
    catch e as Error
        echo! e.message;
    end
end
```

```text
opened
saved
closed
disk is full
```

- الجملة استدعاء أو إسناد، وبتتحسب وقت ما تتنفذ مش وقت ما تتكتب.
- قيمة `return` بتتحسب قبل الجمل المؤجلة.
- ما ينفعش يخرج منها خطأ، وأخطاء التشغيل مش بتشغّلها.

### Result

`throws` كويسة لما الخطأ لازم يطلع لفوق. ولما عايز تحتفظ بالنتيجة كقيمة (تخزنها أو
تبعتها أو تقرر بعدين) فيه `Result of T`، وهو `enum` جاهز من غير `import`:
`Ok(value)` أو `Err(error)`. و`try` قدام استدعاء بيرمي أخطاء بتحوله لـ `Result`.

```nawa
import Nawa.IO;

function half(n as Int) as Int throws
    if n % 2 != 0 then
        throw new Error("${n} is odd");
    end
    return n / 2;
end

function main() as Void
    for n in [8, 7] do
        var result_ as Result of Int = try half(n);
        match result_
            case Ok(value) then
                echo! value;
            case Err(error) then
                echo! error.message;
        end
        echo! result_.getOr(0);
    end
end
```

```text
4
4
7 is odd
0
```

- `isOk()` و`getOr(بديل)`، و`get()` بترجّع القيمة أو ترمي الخطأ تاني.
- `try` محتاجة نوع مكتوب (`Result of Int`) في المتغير أو المعامل أو `return`.
- لو برنامجك فيه حاجة اسمها `Result` هي اللي بتتاخد.

على `Result of T` فيه كمان `map` و `andThen` و `mapError` و `orElse` عشان تربط خطوات ممكن تفشل
(القيمة بتفضل من نفس النوع `T`).

## 16. extend

بتضيف دوال لـ `String` و`List` و`Array of T`. الدالة اللي بتغيّر المصفوفة بتتكتب `mutating`.

```nawa
import Nawa.IO;

extend String
    function shout() as String
        return self.toUpper() + "!";
    end
end

extend Array of Int
    function total() as Int
        var sum = 0;
        for n in self do
            sum += n;
        end
        return sum;
    end
end

function main(args as Array of String) as Void
    echo! "nawa".shout();
    echo! [1, 2, 3].total();
end
```

```text
NAWA!
6
```

### اسم تاني لنوع

`type` بتدي اسم تاني لأي نوع.

```nawa
import Nawa.IO;

type Price = Int;
type Stock = Map of (String, Price);

function main() as Void
    var stock as Stock = ["pen": 3, "book": 20];
    for name, price in stock do
        echo! "${name} ${price}";
    end
end
```

```text
pen 3
book 20
```

### دوال المصفوفات

```nawa
import Nawa.IO;

function main() as Void
    var numbers = [3, 1, 2];
    echo! numbers.map(function(n as Int) => n * 10);
    echo! numbers.filter(function(n as Int) => n > 1);
    echo! numbers.reduce(0, function(total as Int, n as Int) => total + n);
    numbers.sortBy(function(a as Int, b as Int) => a < b);
    echo! numbers.join(" < ");
end
```

```text
[30, 10, 20]
[3, 2]
6
1 < 2 < 3
```

الباقي: `find` و `any` و `all` و `count` و `indexOf` و `copy` و `insert` و `reverse`.
`var b = a;` مرجع لنفس المصفوفة؛ لو عايز نسخة مستقلة استخدم `a.copy()` (نسخة سطحية: العناصر
نفسها ما بتتنسخش). ده ينطبق على المصفوفة اللي جوه `record` أو `struct` كمان.

## 17. macros

الـ macro بتتفرد في مكان استخدامها وقت الترجمة، ومتغيراتها الداخلية ما بتتلخبطش مع متغيراتك.

```nawa
import Nawa.IO;

macro swap!(a as Expr, b as Expr)
    var temp = a;
    a = b;
    b = temp;
end

function main(args as Array of String) as Void
    var temp = 1;
    var other = 2;
    swap! temp, other;
    echo! "${temp} ${other}";
end
```

```text
2 1
```

## 18. المكتبة القياسية

| الاستيراد | فيها |
|---|---|
| `Nawa.IO` | `echo!` |
| `Nawa.Math` | `abs` `min` `max` `sqrt` `approxEqual` |
| `Nawa.File` | `File.read` `write` `append` `lines` `readBytes` `writeBytes` `exists` `delete` |
| `Nawa.Process` | `Process.run` |
| `Nawa.Text` | `StringBuilder` |
| من غير استيراد | `Console.writeLine` `Console.readLine` `Memory.collect`، ودوال النصوص والمجموعات |

النصوص: `length` `contains` `split` `trim` `toUpper` `toLower`.

```nawa
import Nawa.IO;
import Nawa.Math;

function main(args as Array of String) as Void
    echo! Math.max(3, 9);
    echo! Math.approxEqual(0.1 + 0.2, 0.3);
    for word in " a b ".trim().split(" ") do
        echo! word;
    end
end
```

```text
9
true
a
b
```

`File.read(path)` بترجّع `null` لو القراءة فشلت، و`File.write(path, text)` بترجّع `false`.
و`args` فيها اللي بتكتبه بعد اسم الملف.

الملفات الـ binary: `File.readBytes(path)` بترجّع `Array? of Int` (كل byte من 0 لـ 255)، و`writeBytes`
بترجّع `false` ومش بتكتب حاجة لو فيه قيمة برّه المدى.

`Process.run(program, args)` بتشغّل برنامج تاني وتستناه، والمعاملات بتوصله زي ما هي من غير shell.
بترجّع `null` لو البرنامج ما اتشغّلش، وإلا `code` و`output` و`errors`:

```nawa
import Nawa.IO;
import Nawa.Process;

function main() as Void
    var made = Process.run("no-such-program", ["--version"]);
    if made == null then
        echo! "not found";
    else
        echo! "${made.code}: ${made.output}";
    end
end
```

```text
not found
```

الذاكرة بتتنضف لوحدها. `Memory.collect()` بتطلب تنضيف دلوقتي، مثلا بعد ما تخلص من بيانات كبيرة.

- `Memory.used()`: كام byte البرنامج ماسكهم دلوقتي.
- `Memory.limit(bytes)`: لو البرنامج ماسك أكتر من كده حتى بعد التنضيف، بيقف بخطأ
  `memory limit exceeded` بالسطر. `0` بتشيل الحد.
- الحد الافتراضي 4GiB، وتقدر تغيره من برّه بمتغير البيئة `NAWA_MAX_MEMORY` (bytes).
- قراءة ملف أكبر من الباقي من الحد بترجع `null`، وناتج `Process.run` الزيادة بيترمي.
- `Process.run(program, args, 2000)`: البرنامج اللي يعدي الوقت (بالمللي ثانية) بيتوقف و `code`
  بيبقى `-1`.
- أقصى عمق للكود المتداخل حوالي 6000 مستوى.

### مكتبة `Nawa`

| `import` | اللي فيها |
|---|---|
| `Nawa.Path` | `join` `name` `stem` `extension` `parent` |
| `Nawa.Directory` | `list` `create` `delete` (الفاضي بس) `exists` |
| `Nawa.Env` | `get` (متغيرات البيئة) و `exit(code)` |
| `Nawa.Time` | `now()` بالمللي ثانية و `sleep` |
| `Nawa.Random` | `new Random(seed)` و `between(low, high)` و `array.shuffle(random)` |

و `Console.error(text)` بتكتب في خرج الأخطاء من غير `import`. `Random` مش مناسب لكلمات السر.
`Env.exit` بيقفل البرنامج فورا ومن غير ما يشغل `defer`.

```nawa
import Nawa.IO;
import Nawa.Path;
import Nawa.Random;

function main() as Void
    var file = Path.join("data", "names.txt");
    echo! "${Path.stem(file)} ${Path.extension(file)}";

    var random = new Random(42);
    var cards = [1, 2, 3, 4, 5];
    cards.shuffle(random);
    echo! cards;
end
```

```text
names txt
[5, 4, 2, 1, 3]
```

### Nawa.Json

`Json.parse(text)` بيقرا النص لقيمة `Json`، و `write()` بيكتبها في سطر، و `pretty()` على كذا سطر.
اللي يقرا غلط بيرمي `JsonError` بالسطر والعمود.

الـ class أو الـ record اللي `implements Serializable` المترجم بيكتب له `toJson()` و
`fromJson(json)` من الحقول والـ properties الـ public. الأنواع المسموحة: `Int` و `Float` و `Bool`
و `String` و `enum` و `Json` وأي class تاني `Serializable`، ومعاهم `?` و `Array of` و
`Map of (String, ...)`. ولازم ما يكونش له أب ولا أبناء ولا `of`.

```nawa
import Nawa.IO;
import Nawa.Json;

record Port(number as Int, name as String = "?") implements Serializable;

try
    var port = Port.fromJson(Json.parse("{\"number\": 8}"));
    echo! port;
    echo! port.toJson().write();
    echo! Json.parse("[1, [2, 3]]").at(1).at(0).asInt();
    Json.parse("[1,]");
catch e as JsonError
    echo! e.message;
end
```

```text
Port(number: 8, name: ?)
{"number":8,"name":"?"}
2
bad JSON at line 1, column 4: expected a value
```

## 19. تقسيم البرنامج على ملفات

`import shop.Order;` بتحمّل الملف `shop/Order.nw`، ومكانه بيتحسب من فولدر الملف الرئيسي.
الملف المستورد فيه تعريفات بس، من غير أوامر برّه الدوال.

### اسم خاص للملف: as

`import shop.Order as o;` بتوصل لكل اللي في الملف عن طريق `o`: `o.total(order)`،
و`var order as o.Order = new o.Order();`.

- لو كل اللي بيستورد الملف بيستخدم `as`، أساميه بتبقى منفصلة، وممكن يبقى عندك `total` بتاعتك
  و`o.total`. ولو أي ملف استورده من غير `as` أساميه بتبقى مشتركة زي الأول، و`o.total` برضه شغالة.
- في الحالة المنفصلة الاسم الكامل بيظهر وقت الطباعة: `shop.Order.Item(...)`.
- `extend` و`macro` بيفضلوا عامين، و`Nawa.*` ملهاش `as`.

## 20. الاختبارات

`test` بلوك بيتشغّل بـ `nawa test x.nw`، وكل بلوك بيبدأ بذاكرة جديدة.

```nawa
import Nawa.IO;

function double(n as Int) as Int
    return n * 2;
end

test "double"
    assert double(4) == 8;
    assert double(0) == 0;
end

function main(args as Array of String) as Void
    echo! double(21);
end
```

```text
42
```

## 21. الأوامر

| الأمر | بيعمل إيه |
|---|---|
| `nawa file.nw [args]` | يشغّل البرنامج |
| `nawa test file.nw` | يشغّل الاختبارات |
| `nawa tokens file.nw` | يطبع الـ tokens، واحدة في السطر. و `nawa selfhost/lex.nw file.nw` نفس الكلام بـ lexer مكتوب بـ Nawa |
| `nawa expressions file` | كل سطر تعبير، ويطبع شجرته. و `nawa selfhost/parse.nw file` نفس الكلام بـ parser مكتوب بـ Nawa |
| `nawa statements file` | قطع كود بينها سطر `---`، ويطبع شجرة كل قطعة. و `nawa selfhost/parse.nw statements file` نفس الكلام |
| `nawa tree file.nw` | يطبع شجرة التعريفات اللي في الملف. و `nawa selfhost/parse.nw tree file.nw` نفس الكلام بالـ parser المكتوب بـ Nawa |
| `nawa linked file.nw` | يطبع شجرة البرنامج كله (مع الملفات المستوردة والمكتبة) بعد توسيع الـ macros. و `nawa selfhost/link.nw lib/Nawa file.nw` نفس الكلام بـ loader مكتوب بـ Nawa |
| `nawa declarations file.nw` | أول مرحلة من فحص الأنواع: أسماء التعريفات وترتيب كل class (الحقول والـ methods). و `nawa selfhost/check.nw lib/Nawa file.nw declarations` نفس الكلام بـ Nawa |
| `nawa checked file.nw` | فحص الأنواع كله مرة واحدة: `ok` أو أول غلطة، والنسخ المطلوبة من الدوال العامة. و `nawa selfhost/check.nw lib/Nawa file.nw` نفس الكلام بـ Nawa |
| `nawa prepared file.nw` | البرنامج بعد الفحص ونسخ الدوال العامة وكتابة `spawn` وحلقات الـ channels. و `nawa selfhost/ready.nw lib/Nawa file.nw` نفس الكلام بـ Nawa |
| `nawa selfhost/ir.nw lib/Nawa file.nw` | أول مرحلة من الـ compiler بـ Nawa: نفس مخرج `nawa ir` للدوال على `Int` و `Float` و `Bool` و `String` والمصفوفات والـ classes البسيطة (متغيرات وشروط وحلقات وعمليات ونداءات، و `invariant` و `requires` و `ensures` و `old` و `assert` و `null` و `??` و `?.`، وأصناف الأخطاء و `throw` و `try` / `catch` و `defer`، و `record` و `static`، و `enum` و `match`، و `interface` والـ tuples والـ lambdas ودوال المصفوفات (`join` و `map` و `filter`)، والثوابت العامة وتحويل النص لرقم، و `Decimal` و `Char` و `Map` و `Set` و `StringBuilder`، والقيم الافتراضية والـ arguments بالاسم، والأنواع المحدودة زي `Byte` و `UnsignedInteger64`، و `List` و `Any` وتضييق النوع بعد `is`، و `struct`، و `self.(a, b) =`، والقيم الافتراضية لدوال المكتبة و `Math`، ودوال `extend` و `abstract`، و `Result` و `try`، و `enum` العام، والدوال العامة `of T`، والـ ranges بـ `step` وكقيم، والدوال المحلية، و rest parameters، و lambdas من غير أنواع). وبيترجم أمثلة المشروع كلها وكوده هو نفسه بنفس ناتج Rust. غير كده بيكتب `not yet: ...` |
| `nawa selfhost/build.nw lib/Nawa file.nw out.ll` ثم `nawa link out.ll -o out` | برنامج native من المترجم المكتوب بـ Nawa، بكل ميزات اللغة: الـ classes والـ records، و `throw`/`try`، و `Map` و `Decimal`، والـ lambdas والـ tasks، ومعاهم الـ garbage collector. وبيقدر يبني نفسه (bootstrapping) |
| `nawac [--fast] file.nw [-o name]` | نفس المترجم المكتوب بـ Nawa بس في خطوة واحدة، وبيشغّل clang بنفسه. ابنيه مرة بـ `nawa build selfhost/nawac.nw -o nawac`. و `--fast` بيترجم أسرع من غير تحسين، والبرنامج بيبقى أبطأ |
| `nawa setup [folder]` | يكتب المكتبة القياسية والـ runtime اللي `nawac` محتاجهم (من غير folder: في `~/.nawa`). شغّله مرة، وتاني بعد أي تحديث لـ `nawa`. ولو الـ folder غير الافتراضي حط مكانه في `NAWA_HOME` |
| `nawa build file.nw [-o name]` | يطلّع ملف تنفيذي لكل اللغة (محتاج `clang` من LLVM 23.1): [CLI](CLI.md) |
| `nawa` أو `nawa repl` | يفتح REPL، وفيه `:help` و`:reset` و`:quit` |

ومن غير تثبيت: `cargo run -- file.nw` (الواجهة القديمة بـ Rust). كل الأوامر في [CLI](CLI.md).

## 22. النصوص

`s[i]` بيرجّع حرف (`Char`)، و`s[a..b]` نص جديد (`..<` من غير الأخير)، وتنفع مع المصفوفات كمان.
النص ما بيتعدلش، والعدّ بالحروف مش البايتات.

```nawa
import Nawa.IO;

function main(args as Array of String) as Void
    var name = "Nawa لغة";
    echo! name[0];
    echo! name[0..<4];
    echo! ["a", "b", "c", "d"][1..2].join(",");
    for c in "ab" do
        echo! c.code();
    end
    echo! name.indexOf("لغة") ?? -1;
    echo! name.replace("Nawa", "نوا");
    echo! "7".padLeft(3, '0');
    echo! "-".repeat(5);
    echo! 3.14159.toFixed(2);
    echo! ["a", "b"].join(", ");
    echo! '5'.isDigit();
    echo! Char.from(65) ?? '?';
end
```

```text
N
Nawa
b,c
97
98
5
نوا لغة
007
-----
3.14
a, b
true
A
```

الدوال كمان: `startsWith` `endsWith` `padRight` `isLetter` `isAlphanumeric` `isWhitespace`.

### نص متعدد السطور

المسافات المشتركة في أول السطور بتتشال.

```nawa
import Nawa.IO;

function main(args as Array of String) as Void
    var text = """
        first line
          second line
        """;
    echo! text;
end
```

```text
first line
  second line
```

### StringBuilder

لما تبني نص كبير حتة حتة، ده أسرع بكتير من `+=`.

```nawa
import Nawa.IO;
import Nawa.Text;

function main(args as Array of String) as Void
    var builder = new StringBuilder();
    for i in 1..3 do
        builder.add(i);
        builder.add(";");
    end
    echo! builder.toString();
    echo! builder.length;
end
```

```text
1;2;3;
6
```

### مصفوفات متداخلة عميقة

`Array with depth 3 of Int` هي نفسها `Array of Array of Array of Int`، مكتوبة أقصر. العمق رقم من 1 إلى 64،
والمصفوفات الداخلية ما بتتعملش لوحدها. (في الواجهة المكتوبة بـ Nawa بس.)

### مصفوفات مستطيلة

    var matrix as Array of Int[10, 20];        // 200 صفر
    matrix[2, 5] = 100;
    var names as Array of String[2, 2] = "x";  // القيمة اللي يبدأ بيها كل عنصر

    function trace(m as Array with rank 2 of Int) as Int
        var sum = 0;
        for i in 0..<m.shape()[0] do
            sum += m[i, i];
        end
        return sum;
    end

الأحجام ثابتة بعد الإنشاء، وكل index بيتفحص. `var b = matrix;` مش نسخة: `matrix.copy()` هي النسخة.
التفاصيل في [ar/ARRAYS.md](ARRAYS.md). (في الواجهة المكتوبة بـ Nawa بس.)

### اختصارات للكتابة

- `a[^1]` آخر عنصر، و `a[0..^1]` الكل ما عدا الأخير.
- `[..a, 5, ..b]` بيحط عناصر القوايم جوه قايمة جديدة.
- `user?.name = "x";` بيتنفذ بس لو `user` مش `null`.
- `r"C:\new"` نص زي ما هو. و `\u{48}` حرف برقمه.
- `nameof(user.name)` يدي `"name"`.
- `var p as Point = new(1, 2);`
- `params` في آخر دالة (برا الـ class) بتاخد أي عدد. ولو معاك قايمة جاهزة: `f(..a)`.
- في function value ممكن ما تكتبش أنواع الأسماء لو المكان اللي بياخدها يعرفها.
- ممكن تكتب statements برا أي دالة، وهي تبقى `main`. ساعتها ما تكتبش `main`.

```nawa
import Nawa.IO;

function total(params numbers as Array of Int) as Int
    return numbers.reduce(0, function(a, b) => a + b);
end

var items = [1, 2, 3];
echo! items[^1];
echo! [0, ..items];
echo! total(4, 5);
echo! total(..items);
echo! items.map(function(x) => x * 10);
echo! r"C:\new";
```

```text
3
[0, 1, 2, 3]
9
6
[10, 20, 30]
C:\new
```

## 23. الأرقام و Decimal

```nawa
import Nawa.IO;

function main(args as Array of String) as Void
    echo! 1_000_000;
    echo! 0xFF;
    echo! 0b1010;
    echo! 2 ** 10;
    echo! (6 & 3) | (1 << 4);
    echo! 5 ^ 1;
    echo! ~0;
end
```

```text
1000000
255
10
1024
18
4
-1
```

### Decimal للفلوس

`Float` تقريبي، فما ينفعش للحسابات المالية. `Decimal` نوع أساسي دقيق (من غير `import`)، ورقمه بيتكتب بـ `d` في الآخر.

```nawa
import Nawa.IO;

function main(args as Array of String) as Void
    echo! 0.1 + 0.2;
    echo! 0.1d + 0.2d;
    var price = 19.99d;
    echo! price * 3d;
    echo! 10.00d / 4d;
    echo! 1d / 3d;
    echo! 2.675d.round(2);
    echo! 5d.toFixed(2);
    var typed = Decimal("12.50") ?? 0d;
    echo! typed + Decimal(1);
end
```

```text
0.30000000000000004
0.3
59.97
2.50
0.3333333333333333
2.68
5.00
13.50
```

- `Int` بيدخل معاه عادي في العمليات والمقارنة (`price * quantity`)، لأن مفيش حاجة بتضيع.
- `Float` ما بيتخلطش معاه: `price * 0.5` خطأ، اكتب `price * 0.5d`.
- `+ - *` دقيقة. القسمة لحد 16 خانة، ونص المسافة بيروح للزوجي.
- `round` و`toFixed` بيقرّبوا النص بعيد عن الصفر، ومن 0 لـ 28 خانة.
- لحد حوالي 38 رقم، وبعدها خطأ `Decimal overflow` بدل نتيجة غلط.
- `Decimal(1.5)` خطأ عن قصد، لأن الـ `Float` نفسه مش دقيق.

## 24. باقي الأنواع

### من غير import

`Integer` و`Double` و`Boolean` و`Character` أسماء تانية لـ `Int` و`Float` و`Bool` و`Char`.
و`Byte` من 0 لـ 255: الفحص بيحصل وقت التخزين فيه، والحساب بيه بيطلع `Int`.

```nawa
import Nawa.IO;

function main(args as Array of String) as Void
    var b as Byte = 200;
    echo! b + b;
    var n as Integer = 100;
    b += n;
end
```

```error
300 does not fit in Byte
```

### Set

كل قيمة مرة واحدة، بترتيب الإضافة.

```nawa
import Nawa.IO;

function main(args as Array of String) as Void
    var a = new Set of String();
    a.add("router");
    a.add("switch");
    echo! a.add("router");
    echo! a.length;
    var b = new Set of String();
    b.add("switch");
    echo! a.except(b).items().join(", ");
    echo! a.contains("switch");
end
```

```text
false
2
router
true
```

الدوال: `add` `remove` `contains` `clear` `items` `union` `intersect` `except` و`length`.
القيم المسموحة: `Int` و`String` و`Char` و`Bool` و`enum` والأنواع المحدودة.

### من Nawa.Types

```nawa
import Nawa.IO;
import Nawa.Types.*;

function main(args as Array of String) as Void
    var port as Word = 8080;
    var small as ShortString = "abc";
    var big = UnsignedInteger64("18446744073709551615") ?? UnsignedInteger64(0);
    echo! port;
    echo! small;
    echo! big;
    echo! Word("70000") == null;
end
```

```text
8080
abc
18446744073709551615
true
```

| النوع | المدى أو المعنى |
|---|---|
| `Bit` | 0 أو 1 |
| `Short` | من -32768 لـ 32767 |
| `Word` | من 0 لـ 65535 |
| `Int32` `SignedInteger32` | 32 بت بإشارة |
| `UnsignedInteger32` | من 0 لـ 4294967295 |
| `Long` `Int64` `SignedInteger` `SignedInteger64` | نفس `Int` |
| `UnsignedInteger` `UnsignedInteger64` | من 0 لـ 18446744073709551615 |
| `Float32` | دقة 32 بت |
| `Float64` `Real` | نفس `Float` |
| `AnsiCharacter` | حرف كوده من 0 لـ 255 |
| `WideCharacter` | حرف كوده من 0 لـ 65535 |
| `ShortString` | لحد 255 حرف |
| `AnsiString` | حروفه من 0 لـ 255 |
| `WideString` | نفس `String` |

- القيمة برّه المدى خطأ، مش بتلف.
- `Short("12")` بترجّع `null` لو النص مش رقم في المدى.
- `is` ما بتشتغلش مع الأنواع المحدودة (استخدم `is Int`)، ما عدا `UnsignedInteger64`.
- لو برنامجك فيه نوع أو دالة بنفس أي اسم من دول، بتاعك هو اللي يغلب.

## 25. المهام والقنوات

`spawn` بتشغّل دالة كمهمة مستقلة (green thread)، و `wait` بتستنى نتيجتها:

```nawa
import Nawa.IO;

function square(x as Int) as Int
    return x * x;
end

var a = spawn square(3);
var b = spawn square(4);
echo!(a.wait() + b.wait());
```
```text
25
```

المهام بتتكلم مع بعض من خلال `Channel`:

```nawa
import Nawa.IO;

function produce(out as Channel of Int)
    for i in [1..3] do
        out.send(i);
    end
    out.close();
end

var numbers = new Channel of Int();
spawn produce(numbers);
for n in numbers do
    echo!("got ${n}");
end
```
```text
got 1
got 2
got 3
```

| العملية | معناها |
|---|---|
| `spawn f(x)` | تبدأ `f(x)` كمهمة، وترجّع `Task of T` |
| `task.wait()` | تستنى المهمة تخلص وترجّع قيمتها |
| `task.done()` | خلصت ولا لسه |
| `new Channel of T()` | قناة من غير مكان: `send` بيستنى لحد ما حد يستلم |
| `new Channel of T(n)` | قناة فيها `n` أماكن: `send` بيستنى لما تتملي بس |
| `send` / `receive` | إرسال واستلام. `receive` بترجّع `null` لو القناة اتقفلت وفضيت |
| `close` | مفيش قيم تانية هتيجي |
| `for x in channel` | تستلم لحد ما القناة تتقفل وتفضى |
| `Scheduler.pause()` | تدّي الدور للمهام التانية |

قواعد مهمة:

- مهمة واحدة بس بتشتغل في المرة. الدور بيتنقل لما المهمة تستنى (`wait` أو `send` أو `receive`) أو تنام (`Time.sleep`) أو تخلص. عشان كده الترتيب ثابت في كل تشغيل ومفيش locks.
- ده تنظيم للشغل مش تشغيل على أكتر من نواة. حلقة طويلة أو `Console.readLine` بتوقّف باقي المهام لحد ما تخلص.
- البرنامج ما بيخلصش غير لما كل المهام تخلص. لو مهمة بتستقبل من قناة، لازم القناة تتقفل بـ `close`.
- لو كل المهام مستنية بعض، البرنامج بيقف بخطأ `deadlock` وبيوريك السطر.
- المهمة ما ينفعش ترمي `throw` للي مستنيها. امسك الخطأ جواها ورجّع قيمة أو `Result`.
- القيم اللي بين أقواس `spawn f(x)` بتتحسب جوه المهمة لما تبدأ، مش وقت سطر الـ `spawn`.

## 26. حدود اللغة حاليا

- المصفوفات بتتمرر بالمرجع، فاللي معاه المرجع يقدر يغيّرها.
- مفيش function overloading: دالتين بنفس الاسم خطأ.
- مفيش مكتبات خارجية ولا مدير حزم.

## 27. ميزات الأنظمة

المؤشرات و `Slice` و `unsafe` والذاكرة اليدوية واستدعاء C: للبرامج المبنية بس (`nawa build`). شرحها في [NAWA Systems](SYSTEMS.md)، ومثالها في `examples/systems/reading.nw`.
