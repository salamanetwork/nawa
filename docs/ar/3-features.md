# كتالوج الميزات: كل ميزة وكل الأساليب التي تُكتب بها

> **مؤرشف:** سجل تاريخي لا يُحدَّث، وقد يصف سلوكًا قديمًا. الحالي في [الفهرس](INDEX.md).

هذا الفصل مرتَّب حسب السؤال «أريد أن أفعل كذا، فكم طريقة لدي؟». والشرح المفصل لكل ميزة وقواعدها في الملحق (دليل اللغة).
كل مثال هنا يُشغَّل مع `cargo test`، والناتج المكتوب تحته هو الناتج الفعلي.

## 1. تعريف متغير أو قيمة

| الأسلوب | متى تستخدمه |
|---|---|
| `var x = 5;` | النوع واضح من القيمة (type inference) |
| `var x as Float = 5.0;` | تريد النوع مكتوبًا، أو لا تكفي القيمة وحدها |
| `const LIMIT = 10;` | قيمة ثابتة |
| `var (a, b) = (1, "x");` | تفكيك tuple إلى متغيرين |
| `type Price = Int;` | اسم آخر (alias) لنوع |

```nawa
import Nawa.IO;

type Price = Int;
const LIMIT = 10;

var count = 3;
var total as Float = 2.5;
var (name, age) = ("Ahmed", 40);
var cost as Price = LIMIT * count;
echo! "${count} ${total} ${name} ${age} ${cost}";
```

```text
3 2.5 Ahmed 40 30
```

## 2. النصوص

| الأسلوب | متى |
|---|---|
| `"أهلا ${name}"` | interpolation: أنظف طريقة لدمج القيم |
| `"a" + b` | دمج بسيط |
| `"""..."""` | نص على عدة أسطر |
| `r"C:\new"` | raw text: تبقى `\` كما هي |
| `StringBuilder` (`import Nawa.Text;`) | بناء نص كبير في حلقة (أسرع) |

```nawa
import Nawa.IO;
import Nawa.Text;

var name = "Nawa";
echo! "hello ${name}";
echo! "hello " + name;
echo! r"C:\new\file";
echo! """
    line one
      line two
    """;
var made = new StringBuilder();
for i in 1..3 do
    made.add(i);
end
echo! made.toString();
echo! "${name[0]} ${name[1..2]} ${name[^1]} ${name.length}";
```

```text
hello Nawa
hello Nawa
C:\new\file
line one
  line two
123
N aw a 4
```

## 3. الشروط

| الأسلوب | متى |
|---|---|
| `if / else if / else` | أوامر حسب شرط |
| `match` بوصفها تعبيرًا | تريد **قيمة** حسب الحالة |
| `match` بوصفها جملة (`case ... then`) | تريد **أوامر** حسب الحالة |
| `??` | قيمة بديلة عند `null` |

```nawa
import Nawa.IO;

var score = 75;
if score > 90 then
    echo! "A";
else if score > 60 then
    echo! "B";
else
    echo! "C";
end

var grade = match score
    case 100 => "full";
    case 0, 1 => "almost nothing";
    case 50..99 when score % 5 == 0 => "passed, round";
    case 50..99 => "passed";
    else => "failed";
end;
echo! grade;

match score
    case < 0, > 100 then echo! "impossible";
    case >= 50 and < 80 then echo! "middle";
    else echo! "other";
end
```

```text
B
passed, round
middle
```

## 4. الحلقات

| الأسلوب | ما الذي يعدّه |
|---|---|
| `for i in 1..3` | من 1 إلى 3 (شاملة) |
| `for i in 0..<3` | من 0 إلى 2 |
| `for i in 10..1 step -4` | بخطوة، وتنازليًا |
| `for c in 'a'..'c'` | حروف |
| `for x in array` / `for c in text` | عناصر أو حروف |
| `for key, value in map` | المفتاح والقيمة معًا |
| `for x in channel` | حتى تُغلق القناة |
| `while` شرط `do` | عندما يكون العدد غير معروف |

```nawa
import Nawa.IO;

var out = "";
for i in 1..3 do out += "${i} "; end
for i in 0..<3 do out += "${i} "; end
for i in 10..1 step -4 do out += "${i} "; end
for c in 'a'..'c' do out += "${c} "; end
for x in [7, 8] do out += "${x} "; end
echo! out;
for key, value in ["pen": 3, "book": 20] do
    echo! "${key}=${value}";
end
var n = 0;
while n < 100 do
    n += 1;
    if n % 2 != 0 then continue; end
    if n > 5 then break; end
end
echo! n;
```

```text
1 2 3 0 1 2 10 6 2 a b c 7 8 
pen=3
book=20
6
```

## 5. الدوال

| الأسلوب | متى |
|---|---|
| `function f(a as Int) as Int` | الشكل العادي |
| قيمة افتراضية `b as Int = 1` | معامل اختياري |
| `f(b = 2, a = 1)` | named arguments للوضوح |
| `params n as Array of Int` | أي عدد من المعاملات (ولقائمة جاهزة `f(..list)`) |
| دون أنواع `function add(a, b)` | دالة صغيرة تعمل على أكثر من نوع |
| `of T` / `of T as Comparable` | generic بنوع واضح وشرط |
| `function(x as Int) => x * 2` | lambda: دالة كقيمة |
| دالة داخل دالة | مساعد محلي يرى متغيرات الدالة التي تحتويه |
| `x \|> f(y)` و `compose(f, g)` | تسلسل عمليات |
| `extend String ... end` | تضيف method إلى نوع موجود |

```nawa
import Nawa.IO;

function greet(name as String, greeting as String = "hi") as String
    return "${greeting} ${name}";
end

function total(params numbers as Array of Int) as Int
    return numbers.reduce(0, function(a, b) => a + b);
end

function add(a, b)
    return a + b;
end

function biggest of T as Comparable(a as T, b as T) as T
    if a > b then
        return a;
    end
    return b;
end

function twice(x as Int) as Int
    return x * 2;
end

extend String
    function shout() as String
        return self.toUpper() + "!";
    end
end

echo! greet("Ahmed");
echo! greet(greeting = "hello", name = "Sara");
echo! total(1, 2, 3);
echo! total(..[4, 5]);
echo! add(1, 2);
echo! add("a", "b");
echo! biggest(3, 9);
var triple = function(x as Int) => x * 3;
echo! triple(4);
echo! 5 |> twice;
var both = compose(twice, triple);
echo! both(2);
function scaled(x as Int) as Int
    var factor = 10;
    function times() as Int
        return x * factor;
    end
    return times();
end
echo! scaled(3);
echo! "nawa".shout();
```

```text
hi Ahmed
hello Sara
6
9
3
ab
9
12
10
12
30
NAWA!
```

## 6. تعريف نوع بيانات

هذه أهم مقارنة في اللغة:

| النوع | يُقارَن بـ | هل تتغير الحقول؟ | وراثة | استخدمه عندما |
|---|---|---|---|---|
| `class` | المرجع (هو نفسه) | نعم، من خلال `self` | نعم | يكون لديك كائن له حالة وسلوك |
| `record` | القيمة | لا | لا | بيانات ثابتة (نتيجة، سجل) |
| `struct` | القيمة | نعم، لهذا المتغير وحده | لا | قيمة صغيرة تُعدَّل دون أن تؤثر في غيرها |
| `enum` | القيمة | لا | لا | اختيار من حالات محددة |
| `enum` ببيانات | القيمة | لا | لا | لكل حالة بيانات مختلفة |
| `Tuple` | القيمة | لا | لا | عدة قيم معًا دون اسم |
| `static class` | — | الـ static فقط | لا | دوال مجمَّعة تحت اسم |
| `new class(...)` | المرجع | نعم | ينفذ interface | كائن يُستخدم مرة واحدة في موضعه |

```nawa
import Nawa.IO;

class Counter
    private
        var value as Int = 0;
    end
    public
        function add() as Void
            self.value += 1;
        end
        function current() as Int
            return self.value;
        end
    end
end

class Rect(width as Int, height as Int = 1)
end

record Point(x as Int, y as Int);
struct Spot(x as Int, y as Int);

enum Color
    define Red;
    define Green;
end

enum Shape
    define Circle(radius as Float);
    define Square(side as Float);
end

var counter = new Counter();
counter.add();
echo! counter.current();
echo! new Rect(3).width;
echo! new Point(1, 2) == new Point(1, 2);
var a = new Spot(1, 1);
var b = a;
b.x = 9;
echo! "${a} ${b}";
echo! Color.Green;
var shape = Shape.Circle(2.0);
match shape
    case Circle(r) then echo! "circle ${r}";
    case Square(s) then echo! "square ${s}";
end
```

```text
1
3
true
Spot(x: 1, y: 1) Spot(x: 9, y: 1)
Color.Green()
circle 2.0
```

## 7. التعامل مع null

النوع العادي **لا يقبل** `null`. يجب أن تكتب `T?`.

| الأسلوب | معناه |
|---|---|
| `if x != null then` | بعده يصبح `x` من النوع `T` (narrowing) |
| `x ?? y` | إذا كانت `null` فخذ `y` |
| `x?.member` | اقرأ فقط إذا لم تكن `null` |
| `Int("12") ?? 0` | تحويل نص إلى رقم دون أخطاء |

```nawa
import Nawa.IO;

function show(name as String?) as String
    if name != null then
        return "name of ${name.length}";
    end
    return "no name";
end

var empty as String? = null;
echo! show(empty);
echo! show("Nawa");
echo! empty ?? "default";
echo! empty?.length ?? -1;
echo! Int("12") ?? 0;
```

```text
no name
name of 4
default
-1
12
```

## 8. الأخطاء: لديك 4 أدوات مختلفة

| الأداة | استخدمها عندما | وإذا حدث |
|---|---|---|
| `throws` + `try/catch` | خطأ **متوقع** يستطيع المستدعي التصرف فيه | يُلتقط بـ `catch` |
| `Result of T` | تريد النتيجة **قيمةً** تخزنها أو تربط بها خطوات | `Ok` أو `Err` |
| `T?` | «لا توجد نتيجة» دون تفاصيل | `null` |
| العقود و `assert` | **خطأ في الكود** نفسه | يتوقف البرنامج، ولا توجد `catch` |

```nawa
import Nawa.IO;

function half(n as Int) as Int throws
    if n % 2 != 0 then
        throw new Error("${n} is odd");
    end
    return n / 2;
end

function work() as Void
    defer echo! "done";
    try
        echo! half(8);
        echo! half(7);
    catch e as Error
        echo! e.message;
    end
end

work();
var kept as Result of Int = try half(10);
match kept
    case Ok(value) then echo! value;
    case Err(error) then echo! error.message;
end
echo! kept.getOr(0);
```

```text
4
7 is odd
done
5
5
```

## 9. العقود (هوية Nawa)

| الكلمة | متى تُفحص |
|---|---|
| `requires` | قبل الدالة: مسؤولية المستدعي |
| `ensures` | بعد الدالة: مسؤولية الدالة (`result` و `old(x)`) |
| `invariant` | على الكائن بعد إنشائه وعند كل استدعاء من خارجه |
| `assert` | في أي موضع |

```nawa
import Nawa.IO;

class Account
    invariant self.balance >= 0

    private
        var balance as Int = 0;
    end

    public
        function deposit(value as Int) as Int
            requires value > 0
            ensures result == old(self.balance) + value

            self.balance += value;
            return self.balance;
        end
    end
end

var account = new Account();
echo! account.deposit(50);
echo! account.deposit(-1);
```

```error
'requires' contract failed
```

## 10. المجموعات

| النوع | طريقة الكتابة | استخدمه عندما |
|---|---|---|
| `Array of T` | `[1, 2]` أو `[1..5]` | عناصر من نوع واحد بالترتيب |
| `List` | `[1, "two"]` مع `as List` | أنواع مختلطة |
| `Map of (K, V)` | `["a": 1]` و `[:]` للفارغة | البحث بمفتاح |
| `Set of T` | `new Set of String()` | دون تكرار |
| `Tuple` | `(1, "a")` | قيم ثابتة العدد |

```nawa
import Nawa.IO;

var numbers = [3, 1, 2];
numbers.add(4);
numbers.sort();
echo! numbers;
echo! numbers.filter(function(n) => n > 1).map(function(n) => n * 10);
echo! [0, ..numbers];
echo! "${numbers[^1]} ${numbers[0..<2]}";
var mixed as List = [1, "two", [true]];
echo! mixed;
var stock as Map of (String, Int) = [:];
stock["pen"] = 3;
echo! stock["pen"] ?? 0;
var seen = new Set of String();
seen.add("a");
seen.add("a");
echo! seen.length;
```

```text
[1, 2, 3, 4]
[20, 30, 40]
[0, 1, 2, 3, 4]
4 [1, 2]
[1, two, [true]]
3
1
```

## 11. البرمجة الكائنية

| الميزة | طريقة الكتابة |
|---|---|
| الوراثة | `open class A` ثم `class B inherits A` و `override` |
| interface | `interface I` و `implements I, J` (ويمكن أن تكون فيها دوال ذات جسم وعقود) |
| abstract | `abstract class` و `abstract function` |
| property | `property name as String private set;` أو `get` / `set` |
| الظهور | `private` و `protected` و `public` |
| generic class | `class Stack of T` |

```nawa
import Nawa.IO;

interface Named
    function name() as String;
    function hello() as String
        return "hello ${self.name()}";
    end
end

abstract class Animal implements Named
    public
        abstract function name() as String;
        abstract function sound() as String;
    end
end

class Dog inherits Animal
    public
        override function name() as String
            return "dog";
        end
        override function sound() as String
            return "woof";
        end
    end
end

class Stack of T
    private
        var items as Array of T = [];
    end
    public
        property size as Int
            get
                return self.items.length;
            end
        end
        function push(item as T) as Void
            self.items.add(item);
        end
    end
end

var pet as Animal = new Dog();
echo! "${pet.hello()}: ${pet.sound()}";
var stack = new Stack of Int();
stack.push(1);
echo! stack.size;
```

```text
hello dog: woof
1
```

## 12. التزامن (green threads)

| الأسلوب | متى |
|---|---|
| `spawn f(x)` ثم `wait()` | عمل مستقل له نتيجة |
| `Channel of T` | مهام يرسل بعضها إلى بعض |

مهم: هذا **تنظيم** للعمل على نواة واحدة، وليس تشغيلًا متوازيًا.

```nawa
import Nawa.IO;

function produce(out as Channel of Int)
    for i in 1..3 do
        out.send(i * i);
    end
    out.close();
end

function square(x as Int) as Int
    return x * x;
end

var task = spawn square(6);
echo! task.wait();
var numbers = new Channel of Int();
spawn produce(numbers);
for n in numbers do
    echo! n;
end
```

```text
36
1
4
9
```

## 13. macros و JSON

تُوسَّع `macro` وقت الترجمة (و `echo!` نفسها macro). و `implements Serializable` تكتب لك `toJson` و `fromJson`.

```nawa
import Nawa.IO;
import Nawa.Json;

macro swap!(a as Expr, b as Expr)
    var temp = a;
    a = b;
    b = temp;
end

record Port(number as Int, name as String) implements Serializable;

var x = 1;
var y = 2;
swap! x, y;
echo! "${x} ${y}";
echo! new Port(22, "ssh").toJson().write();
```

```text
2 1
{"number":22,"name":"ssh"}
```

## 14. طرق تشغيل البرنامج نفسه

| الأمر | النتيجة | متى |
|---|---|---|
| `nawa file.nw` | يعمل على الـ VM فورًا | أثناء الكتابة |
| `nawa test file.nw` | يشغّل كتل `test` | للتحقق |
| `nawa` | REPL | تجربة سطر |
| `nawa build file.nw -o app` | برنامج native (المترجم المكتوب بـ Rust) | التسليم |
| `nawac file.nw -o app` | برنامج native (المترجم المكتوب بـ Nawa) | الناتج نفسه، من المترجم الذي يكتب نفسه |
| `nawac --fast file.nw` | ترجمة أسرع، برنامج أبطأ | أثناء تجربة native |

## 15. أشياء غير موجودة (حتى لا تبحث عنها)

| الشيء | البديل حاليًا |
|---|---|
| function overloading (دالتان بالاسم نفسه) | قيم افتراضية، أو دالة دون أنواع، أو أسماء مختلفة |
| `if` بوصفها تعبيرًا (`var x = if ... end`) | `match` |
| `invariant` للحلقات | `assert` داخل الحلقة |
| interface عام (`interface Repo of T`) | ما زال ضمن الخطة |
| شبكة (TCP/HTTP) و CSV | ما زالت ضمن الخطة |
| مكتبات خارجية ومدير حزم | لا يوجد |
| تشغيل متوازٍ على أكثر من نواة | green threads فقط |
