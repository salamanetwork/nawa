# دليل لغة Nawa

[English](../en/GUIDE.md) | [العربية](GUIDE.md)

كل مثال هنا برنامج كامل. احفظه في ملف `x.nw` وشغّله بـ `nawa x.nw` (أو `cargo run -- x.nw`). التثبيت في [البداية](GETTING-STARTED.md).
وتُشغَّل هذه الأمثلة كلها مع `cargo test`، ويُقارَن الناتج المكتوب تحت كل مثال بالناتج الفعلي.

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

يبدأ البرنامج من `main`. وتطبع `echo!` سطرًا، وهي من `Nawa.IO`.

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

يُستنتج النوع من القيمة، أو تكتبه بـ `as`. الأنواع الأساسية: `Int` و`Float` و`Bool` و`Char` و`String`.
`const` قيمة لا تتغير. وتضع `${...}` قيمةً داخل النص.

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

تُرجع `Int(...)` و`Float(...)` القيمة `null` إذا لم يكن النص رقمًا.

## 3. الشروط والتكرار

المقارنة والمنطق: `== != < <= > >=` و`and` و`or` و`not`.
`1..3` تشمل 3، أما `0..<3` فلا تشمل 3.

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

`[1..5]` مصفوفة من 1 إلى 5، و `[1..<5]` دون العدد 5. وتحدد `step` مقدار الخطوة، وإذا كانت سالبة يكون العدّ
تنازليًا. ودون `step` سالبة تكون `10..1` فارغة. ويمكن العدّ بالحروف أيضًا، وكذلك داخل `match`.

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

الخطوة التي قيمتها 0 خطأ وقت التشغيل.

**انتبه:** تكون `else if` سلسلة واحدة لها `end` واحدة عندما تكون الكلمتان **في السطر نفسه**. أما إذا كتبت `if` في سطر جديد بعد `else`، فهي `if` عادية داخل `else` ولها `end` خاصة بها:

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

يمكن أن يكون للمعامل قيمة افتراضية، ويمكن تمريره باسمه.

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

النوع العادي لا يقبل `null`. الذي يقبله هو `T?`، ويجب التحقق منه قبل استخدامه.
تعطي `??` قيمة بديلة، وتستخدم `?.` القيمة فقط إذا لم تكن `null`.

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

يضيّق الفحص نوع المتغيرات المحلية والمعاملات فقط. أما الحقل فضعه أولًا في متغير.

## 6. الـ classes

لا تتغير الحقول إلا من خلال `self`. والـ constructor دالة باسم الـ class ونوعها `Self`.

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

- `requires`: شرط يجب أن يتحقق قبل الدالة.
- `ensures`: شرط يجب أن يتحقق عند رجوع الدالة رجوعًا عاديًا. `result` هي القيمة المُرجَعة، و`old(x)` هي قيمة `x` قبل الدالة.
- `invariant`: شرط على الكائن يُفحص بعد إنشائه، وعند كل استدعاء من خارجه، حتى لو خرجت الدالة بخطأ.

إذا انتُهك عقد يتوقف البرنامج. وهذا ليس خطأً تلتقطه بـ `catch`، لأنه يعني وجود خلل في الكود.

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

الـ class والـ method مغلقان ما لم تكتب `open`، ويُكتب تغيير الـ method بـ `override`.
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

### وراثة الواجهات والدوال ذات الجسم

يمكن أن ترث الواجهة واجهة أو أكثر، ويمكن أن يكون لدالة فيها جسم. والـ class الذي لا يكتب
الدالة يأخذ هذا الجسم، أما الذي يكتبها فدالته هي التي تعمل. ولا يرى الجسم إلا دوال الواجهة.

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

- تُلزم `requires` و`ensures` المكتوبتان في الواجهة **كل** class ينفذها.
- إذا قدّمت واجهتان الدالة نفسها بجسمين مختلفين، فعليك أن تكتبها بنفسك.

### abstract

لا يمكن إنشاء كائن بـ `new` من `abstract class`. والدالة `abstract` بلا جسم، وعلى كل class ابن تُنشأ منه
كائنات أن يكتبها بـ `override`.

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

`match` تعبير يُرجع قيمة. وتقبل قيمًا ومدى وأكثر من قيمة وشرط `when`.
ويجب أن تغطي كل الحالات، إما بـ `else` أو بكل قيم الـ `enum`.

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

تحوّل `Name.from(value)` قيمة إلى عضو في الـ `enum`، وتُرجع `null` إذا لم يوجد عضو بهذه القيمة.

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

يمكن لحالات `enum` المكتوب دون `as` أن تحمل بيانات. كل حالة قيمة ثابتة مثل `record`،
وتُنشأ بـ `Shape.Circle(2.0)`.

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

- `match` تأتي أيضًا جملةً: كل حالة `case ... then` وبعدها أي عدد من الجمل، وتنتهي بـ `end`.
- تفكّ `case Circle(r)` البيانات إلى أسماء بالترتيب، وتتجاهل `_` الخانة.
- الحالة التي تسمّي بيانات يجب أن تكون وحدها، دون `,`.
- يجب تغطية كل الحالات، أو كتابة `else`. والأفضل كتابة الحالات كلها: فعند إضافة حالة جديدة
  يخبرك المترجم بكل المواضع التي تنقصها.
- يمكن أن يكون عامًا: `enum Tree of T`. وعندما لا توجد قيمة تحدد `T` (مثل `Tree.Leaf`) يجب كتابة النوع.

### property و protected

تبدو `property` من الخارج كالحقل، وبداخلها `get` و `set`. وكلمة `field` هي القيمة التي
تحتفظ بها الـ property، و `value` هي القيمة الجديدة.

- `property name as String = "";` قراءة وكتابة.
- `property name as String private set;` (أو `protected set`) قراءة فقط من الخارج.
- `property id as Int init;` تأخذ قيمتها في الـ constructor فقط.
- يمكن أن تكون `get` وحدها أو `set` وحدها، ويمكن `open property` و `override property`.

`protected` مثل `private`، غير أن الأبناء يرونها.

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

### أكثر من constructor

يجوز أن يكون للـ class أكثر من constructor، ويجوز حذف `as Self`. النوع الأول يضبط الحقول بنفسه، وكل
constructor إضافي يبدأ بـ `self(...)`، فيُنشئ الكائن بـ constructor آخر ثم يُكمل. وبذلك لا يستطيع أي
constructor أن يترك حقلًا بلا قيمة.

- يُختار الـ constructor الذي يناسب القيم. وعند تعدد المناسبين يُقدَّم الأقل احتياجًا إلى القيم
  الافتراضية، ثم الذي تطابق أنواع معاملاته أنواع القيم. والتساوي خطأ.
- `super(...)` يستدعي النوع الأول فقط، والـ class الابن لا يرث الإضافية، وللـ class العام (generic)
  constructor واحد.
- الإضافية تأخذ قيمها بشكل عادي (دون `ref` أو `take` أو `mut` أو `borrow`).

ويجوز أن تأتي الـ accessors بعد `with`، مثل `with private set` أو `with public get and private set` أو
`with public get, private set` (بأي ترتيب). ولا يُضيَّق عن مستوى الخاصية إلا `set`.

ويجوز جمع القيود بـ `and`، وتُفحص قيود الـ classes والـ records أيضًا. و`Iterable` (المصفوفات والقوائم
والنصوص) و`Stringifiable` (كل ما له قيمة) قيدان كذلك.

```nawa
import Nawa.IO;

class Money
    public
        property amount as Int with private set;
        property unit as String with public get and private set;

        function Money(amount as Int, unit as String = "EGP")
            self.amount = amount;
            self.unit = unit;
        end

        function Money(text as String)
            self(text.length);
            self.amount *= 2;
        end

        function show() as String
            return "${self.amount} ${self.unit}";
        end
    end
end

function biggest of T as Number and Comparable(a as T, b as T) as T
    if a > b then
        return a;
    end
    return b;
end

function main() as Void
    echo! new Money(5).show();
    echo! new Money("abc").show();
    echo! biggest(3, 9);
end
```

```text
5 EGP
6 EGP
9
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

لا يرى الـ class المعرَّف في مكانه متغيرات الدالة؛ القيم التي يحتاجها تمررها إليه بين القوسين.

### أنماط في match

إلى جانب القيم والمدى، يمكن أن تطرح `case` سؤالًا: مقارنة (`< 0`، `!= 3`)، و `and` و `or` و `not`،
وشكل كائن (`{x: 0, y: > 5}`)، وشكل قائمة (`[1, _, ..]` حيث `_` أي عنصر و `..` أي عدد).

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

نوع بيانات تُحدَّد حقوله مرة واحدة، ويُقارَن ويُطبَع بالقيمة.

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

`struct` مثل `record` (مقارنة وطباعة بالقيمة، و`invariant`، وmethods)، ويزيد عليه أن المتغير
الذي يحملها يستطيع تغيير حقل. ويخص التغيير هذا المتغير وحده: لا تتأثر أي نسخة أخرى.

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

- يكون التغيير من خلال متغير باسمه وحده: `a.x = 1`. ولتغيير حقل داخل struct أخرى أو عنصر في مصفوفة: خذ
  نسخة، وغيّرها، ثم ضعها مكانها.
- لا تغيّرها methods الـ struct: `var next = self; next.x = 1; return next;`.
- حاليًا ينشئ كل تعديل نسخة على الـ heap. أما تخزينها في مكانها دون GC فتحسين للسرعة لم
  يُنفَّذ بعد، ولا يغيّر سلوك أي برنامج.

## 11. المجموعات

| النوع | ما يحمله |
|---|---|
| `Array of T` | عناصر من نوع واحد |
| `List` | أنواع مختلفة، دون قائمة داخل قائمة |
| `Tuple of (A, B)` | عدد ثابت من القيم، ولا يتغير |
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

تُكتب `Map` الفارغة `[:]`. وتُرجع `m[key]` القيمة `null` إذا لم يكن المفتاح موجودًا.

تطبع `echo!` و`${...}` المجموعات كلها، ويمكن كتابة نصوص داخل `${...}`:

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

### القراءة حيث قد لا يوجد شيء

‏`a[i]` توقف البرنامج حين تكون `i` خارج المصفوفة. وهذه تسأل أولاً:

```nawa
import Nawa.IO;

function main(args as Array of String) as Void
    var ports = [22, 80];
    echo! ports.getOr(5, 443);
    echo! ports.getOrNull(1) ?? 0;

    var (found, port) = ports.tryGet(0);
    if found then
        echo! port ?? 0;
    end

    echo! ports.removeAtOrNull(9) ?? -1;

    var stock as Map of (String, Int) = ["router": 3];
    echo! stock["cable"] ?? 0;
    echo! stock.has("cable");
end
```

```text
443
80
22
-1
0
false
```

‏`tryGet` للمصفوفات التي قد تكون عناصرها `null`: فهي تقول هل يوجد عنصر أصلاً. وفي الـ `Map` تقوم `has`
و `??` بالعمل نفسه. وهذه في الـ front end المكتوب بـ Nawa.

## 12. Any و is

يقبل `Any` أي قيمة، وتفحص `is` النوع وتضيّقه.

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

يمكن أن تكون للـ method أسماء أنواع خاصة بها، غير أسماء الـ class، ويُعرف نوعها من
المعاملات. ويأخذ كل استدعاء بأنواع جديدة نسخته الخاصة، لذلك لا يمكن أن تكون `open` أو `override`
أو جزءًا من `interface`.

### دوال عامة بتعمل class عام

الدالة التي تكتب `Box of T` بداخلها يجب استدعاؤها بذكر النوع: `boxed of Int(5)`. ويفحصها المترجم
مع كل نوع تُستدعى به، لذلك لا تُفحص الدالة التي لا يستدعيها أحد.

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

### الـ methods العامة (generic)

يجوز أن يكون للـ method معاملات أنواع خاصة به. اكتبها بـ `of`، أو اترك القيم تحددها.
ولا يُستعمل الـ method العام قيمةً: اكتب function value.

```nawa
import Nawa.IO;

class Maker
    public
        function wrap of T(value as T) as Array of T
            return [value, value];
        end
    end
end

function main() as Void
    var maker = new Maker();
    echo! maker.wrap(1);
    echo! maker.wrap of String("a");
end
```

```text
[1, 1]
[a, a]
```

### شروط على T

`of T as Comparable` (أرقام ونصوص وحروف، تُقارَن بـ `<`)، و `of T as Number` (تُجرى عليها العمليات الحسابية)،
و `of T as Name` لـ class أو interface. وتُنشأ نسخة لكل نوع.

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

`function(x as Int) => x * 2` دالة بلا اسم، ونوعها `function(Int) as Int`.
إذا قرأت متغيرًا من المحيط بها أخذت **نسخة** منه وقت إنشائها. وإذا غيّرته صار المتغير
مشتركًا بينها وبين الدالة التي تحتويها (متغيرات `var` والمعاملات، لا متغير `for`).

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

ترى الدالة المحلية متغيرات ما حولها، وتستطيع استدعاء نفسها، لكن دون `of` و `throws`
و `requires` والقيم الافتراضية.

### تمرير القيم: `|>` و compose

`x |> f(y)` هي `f(x, y)`. و `compose(f, g)` دالة تنفذ `f` ثم `g`.
الدالة التي بلا `as` لا تُرجع شيئًا.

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

### معاملات دون أنواع

يمكن للدالة المعرَّفة خارج الـ class ألا تكتب نوع المعامل. يأخذه المترجم من كل استدعاء، وينشئ نسخة لكل
مجموعة أنواع ويفحصها، فيظهر الخطأ وقت الترجمة. ويُعرف نوع الرجوع من أول `return`.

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

- على الدالة التي تستدعي نفسها أن تكتب نوع رجوعها.
- لا تُمرَّر قيمةً (`var f = add;`) لأنه ليس لها نوع واحد.
- الدالة التي لا يستدعيها أحد لا تُفحص.
- أما `function(a, b)` التي بلا اسم فتأخذ الأنواع من الموضع الذي يستقبلها، لا من الاستدعاء.

### الـ callbacks مع الدوال العامة

تأخذ الدالة العامة قيم دوال تستعمل أنواعها أسماء `of` الخاصة بها. و `function(a, b)` التي بلا اسم
تُقرأ بعد بقية الـ arguments، فيجوز كتابتها قبل الـ argument الذي يحدد `T`.

```nawa
import Nawa.IO;

function best of T(items as Array of T, better as function(T, T) as Bool) as T
    var found = items[0];
    for item in items do
        if better(item, found) then
            found = item;
        end
    end
    return found;
end

echo! best([3, 9, 2], function(a, b) => a > b);
```

```text
9
```

أما الدالة العامة التي تبني class عاماً أو تستدعي دالة عامة أخرى بالنوع `T` الخاص بها فتُنسخ لكل
نوع، وتُكتب أنواعها صراحةً: `mergeSort of Int(items, less)`. وما لا تستطيعه قيم الدوال بعد مذكور في
[Callbacks](CALLBACKS.md).

## 15. الأخطاء

ترمي `throw` قيمة `Error` أو نوع يرث منه. والدالة التي قد يخرج منها خطأ يجب أن تُكتب `throws`.

- تحدد `throws Empty` أو `throws Empty, Other` الأنواع، ويشمل كل نوع الأنواع التي ترث منه.
- `throws` وحدها تعني أي `Error`.
- يتأكد المترجم أن كل خطأ معلن إما ملتقَط بـ `catch` أو معلن مرة أخرى.
- يجب أن تكون أسماء الأخطاء على **سطر** `throws` **نفسه**.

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

أخطاء التشغيل، مثل القسمة على صفر أو index خاطئ، ليست `Error` وتوقف البرنامج.

### defer

تؤجل `defer` جملةً حتى ينتهي الـ block الذي هي فيه، بأي طريقة: الوصول إلى نهايته، أو `return` أو
`break` أو `continue`، أو خطأ خارج منه. وتُنفَّذ الأخيرة أولًا.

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

- الجملة استدعاء أو إسناد، وتُحسب وقت تنفيذها لا وقت كتابتها.
- تُحسب قيمة `return` قبل الجمل المؤجلة.
- لا يجوز أن يخرج منها خطأ، ولا تُشغّلها أخطاء التشغيل.

### Result

`throws` مناسبة عندما يجب أن يصعد الخطأ إلى المستدعي. أما إذا أردت الاحتفاظ بالنتيجة قيمةً (تخزنها أو
ترسلها أو تقرر لاحقًا) فهناك `Result of T`، وهو `enum` جاهز دون `import`:
`Ok(value)` أو `Err(error)`. و`try` أمام استدعاء يرمي أخطاء تحوّله إلى `Result`.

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

- `isOk()` و`getOr` (بقيمة بديلة)، و`get()` تُرجع القيمة أو ترمي الخطأ مرة أخرى.
- تحتاج `try` إلى نوع مكتوب (`Result of Int`) في المتغير أو المعامل أو `return`.
- إذا كان في برنامجك شيء اسمه `Result` فهو الذي يُعتمد.

وعلى `Result of T` أيضًا `map` و `andThen` و `mapError` و `orElse` لربط خطوات قد تفشل
(تبقى القيمة من النوع `T` نفسه).

## 16. extend

تضيف دوالَّ إلى `String` و`List` و`Array of T`. والدالة التي تغيّر المصفوفة تُكتب `mutating`.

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

تعطي `type` اسمًا آخر لأي نوع.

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

والباقي: `find` و `any` و `all` و `count` و `indexOf` و `copy` و `insert` و `reverse`.
`var b = a;` مرجع إلى المصفوفة نفسها؛ وإذا أردت نسخة مستقلة فاستخدم `a.copy()` (نسخة سطحية: العناصر
ذاتها لا تُنسخ). وينطبق هذا أيضًا على المصفوفة داخل `record` أو `struct`.

## 17. macros

تُوسَّع الـ macro في موضع استخدامها وقت الترجمة، ولا تختلط متغيراتها الداخلية بمتغيراتك.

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

| الاستيراد | محتوياته |
|---|---|
| `Nawa.IO` | `echo!` |
| `Nawa.Math` | `abs` `min` `max` `sqrt` `approxEqual` |
| `Nawa.File` | `File.read` `write` `append` `lines` `readBytes` `writeBytes` `exists` `delete` |
| `Nawa.Process` | `Process.run` |
| `Nawa.Text` | `StringBuilder` |
| دون استيراد | `Console.writeLine` `Console.readLine` `Memory.collect`، ودوال النصوص والمجموعات |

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

تُرجع `File.read(path)` القيمة `null` إذا فشلت القراءة، وتُرجع `File.write(path, text)` القيمة `false`.
وتحوي `args` ما تكتبه بعد اسم الملف.

الملفات الثنائية: تُرجع `File.readBytes(path)` القيمة `Array? of Int` (كل byte من 0 إلى 255)، وتُرجع `writeBytes`
القيمة `false` ولا تكتب شيئًا إذا كانت فيها قيمة خارج المدى.

تشغّل `Process.run(program, args)` برنامجًا آخر وتنتظره، وتصله المعاملات كما هي دون shell.
وتُرجع `null` إذا لم يعمل البرنامج، وإلا `code` و`output` و`errors`:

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

تُنظَّف الذاكرة تلقائيًا. وتطلب `Memory.collect()` التنظيف الآن، مثلًا بعد الانتهاء من بيانات كبيرة.

- `Memory.used()`: عدد البايتات التي يحتجزها البرنامج الآن.
- `Memory.limit(bytes)`: إذا ظل البرنامج يحتجز أكثر من هذا حتى بعد التنظيف، يتوقف بخطأ
  `memory limit exceeded` مع رقم السطر. و`0` تزيل الحد.
- الحد الافتراضي 4GiB، ويمكنك تغييره من الخارج بمتغير البيئة `NAWA_MAX_MEMORY` (bytes).
- قراءة ملف أكبر من المتبقي من الحد تُرجع `null`، وما يزيد من ناتج `Process.run` يُهمَل.
- `Process.run(program, args, 2000)`: البرنامج الذي يتجاوز المهلة (بالمللي ثانية) يُوقَف ويصبح `code`
  مساويًا `-1`.
- أقصى عمق للكود المتداخل نحو 6000 مستوى.

### مكتبة `Nawa`

| `import` | محتوياته |
|---|---|
| `Nawa.Path` | `join` `name` `stem` `extension` `parent` |
| `Nawa.Directory` | `list` `create` `delete` (للفارغ فقط) `exists` |
| `Nawa.Env` | `get` (متغيرات البيئة) و `exit(code)` |
| `Nawa.Time` | `now()` بالمللي ثانية و `sleep` |
| `Nawa.Random` | `new Random(seed)` و `between(low, high)` و `array.shuffle(random)` |

وتكتب `Console.error(text)` في خرج الأخطاء دون `import`. و`Random` غير مناسب لكلمات السر.
تُنهي `Env.exit` البرنامج فورًا دون تشغيل `defer`.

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

تقرأ `Json.parse(text)` النص إلى قيمة `Json`، وتكتبها `write()` في سطر، و `pretty()` في عدة أسطر.
والقراءة الخاطئة ترمي `JsonError` مع السطر والعمود.

الـ class أو الـ record الذي `implements Serializable` يكتب له المترجم `toJson()` و
`fromJson(json)` من الحقول والـ properties العامة (public). الأنواع المسموحة: `Int` و `Float` و `Bool`
و `String` و `enum` و `Json` وأي class آخر `Serializable`، ومعها `?` و `Array of` و
`Map of (String, ...)`. ويجب ألا يكون له أب ولا أبناء ولا `of`.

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

تحمّل `import shop.Order;` الملف `shop/Order.nw`، ويُحسب موضعه من مجلد الملف الرئيسي.
ولا يحوي الملف المستورد إلا تعريفات، دون أوامر خارج الدوال.

### اسم خاص للملف: as

مع `import shop.Order as o;` تصل إلى كل ما في الملف عن طريق `o`: `o.total(order)`،
و`var order as o.Order = new o.Order();`.

- إذا كان كل من يستورد الملف يستخدم `as` بقيت أسماؤه منفصلة، ويمكن أن تكون لديك `total` خاصة بك
  و`o.total`. وإذا استورده أي ملف دون `as` صارت أسماؤه مشتركة كالسابق، وتبقى `o.total` تعمل أيضًا.
- في الحالة المنفصلة يظهر الاسم الكامل عند الطباعة: `shop.Order.Item(...)`.
- تبقى `extend` و`macro` عامتين، وليس لـ `Nawa.*` صيغة `as`.

## 20. الاختبارات

`test` كتلة تُشغَّل بـ `nawa test x.nw`، وتبدأ كل كتلة بذاكرة جديدة.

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

| الأمر | وظيفته |
|---|---|
| `nawa file.nw [args]` | يشغّل البرنامج |
| `nawa test file.nw` | يشغّل الاختبارات |
| `nawa tokens file.nw` | يطبع الـ tokens، واحدة في كل سطر. و `nawa selfhost/lex.nw file.nw` مثله بـ lexer مكتوب بـ Nawa |
| `nawa expressions file` | كل سطر تعبير، ويطبع شجرته. و `nawa selfhost/parse.nw file` مثله بـ parser مكتوب بـ Nawa |
| `nawa statements file` | مقاطع كود يفصل بينها سطر `---`، ويطبع شجرة كل مقطع. و `nawa selfhost/parse.nw statements file` مثله |
| `nawa tree file.nw` | يطبع شجرة التعريفات في الملف. و `nawa selfhost/parse.nw tree file.nw` مثله بالـ parser المكتوب بـ Nawa |
| `nawa linked file.nw` | يطبع شجرة البرنامج كله (مع الملفات المستوردة والمكتبة) بعد توسيع الـ macros. و `nawa selfhost/link.nw lib/Nawa file.nw` مثله بـ loader مكتوب بـ Nawa |
| `nawa declarations file.nw` | أول مرحلة من فحص الأنواع: أسماء التعريفات وترتيب كل class (الحقول والـ methods). و `nawa selfhost/check.nw lib/Nawa file.nw declarations` مثله بـ Nawa |
| `nawa checked file.nw` | فحص الأنواع كله دفعة واحدة: `ok` أو أول خطأ، والنسخ المطلوبة من الدوال العامة. و `nawa selfhost/check.nw lib/Nawa file.nw` مثله بـ Nawa |
| `nawa prepared file.nw` | البرنامج بعد الفحص ونسخ الدوال العامة وإعادة كتابة `spawn` وحلقات الـ channels. و `nawa selfhost/ready.nw lib/Nawa file.nw` مثله بـ Nawa |
| `nawa selfhost/ir.nw lib/Nawa file.nw` | أول مرحلة من الـ compiler المكتوب بـ Nawa: نفس مخرج `nawa ir` للدوال على `Int` و `Float` و `Bool` و `String` والمصفوفات والـ classes البسيطة (متغيرات وشروط وحلقات وعمليات واستدعاءات، و `invariant` و `requires` و `ensures` و `old` و `assert` و `null` و `??` و `?.`، وأصناف الأخطاء و `throw` و `try` / `catch` و `defer`، و `record` و `static`، و `enum` و `match`، و `interface` والـ tuples والـ lambdas ودوال المصفوفات (`join` و `map` و `filter`)، والثوابت العامة وتحويل النص إلى رقم، و `Decimal` و `Char` و `Map` و `Set` و `StringBuilder`، والقيم الافتراضية والـ arguments بالاسم، والأنواع المحدودة مثل `Byte` و `UnsignedInteger64`، و `List` و `Any` وتضييق النوع بعد `is`، و `struct`، و `self.(a, b) =`، والقيم الافتراضية لدوال المكتبة و `Math`، ودوال `extend` و `abstract`، و `Result` و `try`، و `enum` العام، والدوال العامة `of T`، والـ ranges بـ `step` وقيمًا، والدوال المحلية، و rest parameters، و lambdas دون أنواع). ويترجم أمثلة المشروع كلها وكوده هو نفسه بالناتج نفسه الذي تعطيه Rust. وفيما عدا ذلك يكتب `not yet: ...` |
| `nawa selfhost/build.nw lib/Nawa file.nw out.ll` ثم `nawa link out.ll -o out` | برنامج native من المترجم المكتوب بـ Nawa، بكل ميزات اللغة: الـ classes والـ records، و `throw`/`try`، و `Map` و `Decimal`، والـ lambdas والـ tasks، ومعها الـ garbage collector. ويستطيع بناء نفسه (bootstrapping) |
| `nawac [--fast] file.nw [-o name]` | المترجم المكتوب بـ Nawa نفسه لكن في خطوة واحدة، ويشغّل clang بنفسه. ابنه مرة بـ `nawa build selfhost/nawac.nw -o nawac`. و `--fast` يترجم أسرع دون تحسين، فيكون البرنامج أبطأ |
| `nawa setup [folder]` | يكتب المكتبة القياسية والـ runtime اللذين يحتاجهما `nawac` (دون folder: في `~/.nawa`). شغّله مرة، ثم مرة أخرى بعد أي تحديث لـ `nawa`. وإذا كان المجلد غير الافتراضي فضع موضعه في `NAWA_HOME` |
| `nawa build file.nw [-o name]` | ينتج ملفًا تنفيذيًا للغة كلها (يحتاج `clang` من LLVM 23.1): [CLI](CLI.md) |
| `nawa` أو `nawa repl` | يفتح REPL، وفيه `:help` و`:reset` و`:quit` |

ودون تثبيت: `cargo run -- file.nw` (الواجهة القديمة المكتوبة بـ Rust). كل الأوامر في [CLI](CLI.md).

## 22. النصوص

تُرجع `s[i]` حرفًا (`Char`)، و`s[a..b]` نصًا جديدًا (`..<` دون الأخير)، وتصلح مع المصفوفات أيضًا.
النص لا يُعدَّل، والعدّ بالحروف لا بالبايتات.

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

والدوال أيضًا: `startsWith` `endsWith` `padRight` `isLetter` `isAlphanumeric` `isWhitespace`.

### نص متعدد السطور

تُزال المسافة التي قبل `"""` القافلة من كل سطر. وتعمل الـ escapes، ومنها `\u{...}`، و `${...}` كما في النص
العادي.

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

عند بناء نص كبير قطعةً قطعة، يكون هذا أسرع كثيرًا من `+=`.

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

`Array with depth 3 of Int` هي نفسها `Array of Array of Array of Int`، مكتوبةً باختصار. العمق رقم من 1 إلى 64،
ولا تُنشأ المصفوفات الداخلية تلقائيًا. (في الواجهة المكتوبة بـ Nawa فقط.)

### مصفوفات مستطيلة

    var matrix as Array of Int[10, 20];        // 200 صفر
    matrix[2, 5] = 100;
    var names as Array of String[2, 2] = "x";  // القيمة التي يبدأ بها كل عنصر

    function trace(m as Array with rank 2 of Int) as Int
        var sum = 0;
        for i in 0..<m.shape()[0] do
            sum += m[i, i];
        end
        return sum;
    end

الأحجام ثابتة بعد الإنشاء، ويُفحص كل index. و`var b = matrix;` ليست نسخة: النسخة هي `matrix.copy()`.
التفاصيل في [ar/ARRAYS.md](ARRAYS.md). (في الواجهة المكتوبة بـ Nawa فقط.)

### اختصارات للكتابة

- `a[^1]` آخر عنصر، و `a[0..^1]` الكل ما عدا الأخير.
- `[..a, 5, ..b]` تضع عناصر القوائم داخل قائمة جديدة.
- `user?.name = "x";` تُنفَّذ فقط إذا لم تكن `user` هي `null`.
- `r"C:\new"` نص كما هو. و `\u{48}` حرف برقمه.
- `nameof(user.name)` تعطي `"name"`.
- `var p as Point = new(1, 2);`
- `params` في آخر دالة (خارج الـ class) تقبل أي عدد. وإذا كانت لديك قائمة جاهزة: `f(..a)`.
- في قيمة الدالة يمكنك ألا تكتب أنواع الأسماء إذا كان الموضع الذي يستقبلها يعرفها.
- يمكنك كتابة جمل خارج أي دالة، فتكون هي `main`. وعندئذ لا تكتب `main`.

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

`Float` تقريبي، لذلك لا يصلح للحسابات المالية. `Decimal` نوع أساسي دقيق (دون `import`)، ويُكتب رقمه بلاحقة `d`.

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

- يدخل `Int` معه في العمليات والمقارنة دون قيود (`price * quantity`)، لأنه لا يضيع شيء.
- لا يُخلط `Float` معه: `price * 0.5` خطأ، اكتب `price * 0.5d`.
- `+ - *` دقيقة. القسمة حتى 16 خانة، ومنتصف المسافة يُقرَّب إلى الزوجي.
- تقرّب `round` و`toFixed` النصف بعيدًا عن الصفر، من 0 إلى 28 خانة.
- يصل إلى نحو 38 رقمًا، وبعدها خطأ `Decimal overflow` بدلًا من نتيجة خاطئة.
- `Decimal(1.5)` خطأ عن قصد، لأن الـ `Float` نفسه غير دقيق.

## 24. باقي الأنواع

### من غير import

`Integer` و`Double` و`Boolean` و`Character` أسماء أخرى لـ `Int` و`Float` و`Bool` و`Char`.
و`Byte` من 0 إلى 255: يحدث الفحص وقت التخزين فيه، والحساب به ينتج `Int`.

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

تظهر كل قيمة مرة واحدة، بترتيب الإضافة.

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
| `Short` | من -32768 إلى 32767 |
| `Word` | من 0 إلى 65535 |
| `Int32` `SignedInteger32` | 32 بت بإشارة |
| `UnsignedInteger32` | من 0 إلى 4294967295 |
| `Long` `Int64` `SignedInteger` `SignedInteger64` | نفس `Int` |
| `UnsignedInteger` `UnsignedInteger64` | من 0 إلى 18446744073709551615 |
| `Float32` | دقة 32 بت |
| `Float64` `Real` | نفس `Float` |
| `AnsiCharacter` | حرف رمزه من 0 إلى 255 |
| `WideCharacter` | حرف رمزه من 0 إلى 65535 |
| `ShortString` | حتى 255 حرفًا |
| `AnsiString` | حروفه من 0 لـ 255 |
| `WideString` | نفس `String` |

- القيمة خارج المدى خطأ، ولا تلتف.
- تُرجع `Short("12")` القيمة `null` إذا لم يكن النص رقمًا ضمن المدى.
- لا تعمل `is` مع الأنواع المحدودة (استخدم `is Int`)، باستثناء `UnsignedInteger64`.
- إذا كان في برنامجك نوع أو دالة بأي من هذه الأسماء، فتعريفك هو المعتمد.

## 25. المهام والقنوات

تشغّل `spawn` دالة مهمةً مستقلة (green thread)، وتنتظر `wait` نتيجتها:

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

تتواصل المهام فيما بينها عبر `Channel`:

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
| `spawn f(x)` | تبدأ `f(x)` مهمةً، وتُرجع `Task of T` |
| `task.wait()` | تنتظر انتهاء المهمة وتُرجع قيمتها |
| `task.done()` | هل انتهت أم لا |
| `new Channel of T()` | قناة بلا سعة: ينتظر `send` حتى يستلم أحد |
| `new Channel of T(n)` | قناة فيها `n` مواضع: لا ينتظر `send` إلا عندما تمتلئ |
| `send` / `receive` | إرسال واستلام. تُرجع `receive` القيمة `null` إذا أُغلقت القناة وفرغت |
| `close` | لن تأتي قيم أخرى |
| `for x in channel` | تستلم حتى تُغلق القناة وتفرغ |
| `Scheduler.pause()` | تمنح الدور للمهام الأخرى |

قواعد مهمة:

- تعمل مهمة واحدة فقط في كل مرة. وينتقل الدور عندما تنتظر المهمة (`wait` أو `send` أو `receive`) أو تنام (`Time.sleep`) أو تنتهي. ولهذا يكون الترتيب ثابتًا في كل تشغيل ولا توجد locks.
- هذا تنظيم للعمل وليس تشغيلًا على أكثر من نواة. والحلقة الطويلة أو `Console.readLine` توقف باقي المهام حتى تنتهي.
- لا ينتهي البرنامج إلا بانتهاء كل المهام. وإذا كانت مهمة تستقبل من قناة، فيجب إغلاق القناة بـ `close`.
- إذا انتظرت كل المهام بعضها بعضًا، يتوقف البرنامج بخطأ `deadlock` ويعرض لك السطر.
- لا يمكن للمهمة أن ترمي `throw` إلى من ينتظرها. التقط الخطأ بداخلها وأرجِع قيمة أو `Result`.
- تُحسب القيم بين أقواس `spawn f(x)` داخل المهمة عند بدئها، لا وقت سطر `spawn`.

## 26. حدود اللغة حاليا

- تُمرَّر المصفوفات بالمرجع، لذلك يستطيع من يملك المرجع تغييرها.
- لا يوجد function overloading: دالتان بالاسم نفسه خطأ.
- لا توجد مكتبات خارجية ولا مدير حزم.

## 27. ميزات الأنظمة

المؤشرات و `Slice` و `unsafe` والذاكرة اليدوية واستدعاء C: للبرامج المبنية فقط (`nawa build`). شرحها في [NAWA Systems](SYSTEMS.md)، ومثالها في `examples/systems/reading.nw`.
