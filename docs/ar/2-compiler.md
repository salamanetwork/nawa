# المترجم من الداخل: كيف يعمل

> **مؤرشف:** سجل تاريخي لا يُحدَّث، وقد يصف سلوكًا قديمًا. الحالي في [الفهرس](INDEX.md).

## الصورة الكبيرة

المترجم **خط إنتاج (pipeline)**: تأخذ كل مرحلة صورة من البرنامج وتنتج صورة أقرب إلى الآلة.

```mermaid
flowchart TD
    S["ملف Nawa"] --> L["Loader: يجمع الملفات والمكتبة"]
    L --> X["Lexer: حروف إلى tokens"]
    X --> P["Parser: tokens إلى شجرة AST"]
    P --> M["Expand: يوسّع الـ macros"]
    M --> G["Generics و Desugar: يبسّط"]
    G --> C["Checker: يفحص الأنواع"]
    C --> N["Lowering: إلى NIR"]
    N --> B["bytecode"]
    N --> I["LLVM IR (نص)"]
    B --> V["VM: nawa file.nw"]
    I --> K["clang + runtime"]
    K --> E["برنامج native"]
```

**أهم فكرة:** كل ما قبل NIR مشترك. وبعد NIR طريقان: تشغيل فوري على الـ VM، أو برنامج native. ويجب أن يعطيا **النتيجة نفسها**.

## مثال واحد يمر بالخط كله

```
import Nawa.IO;

function add(a as Int, b as Int) as Int
    return a + b;
end

function main() as Void
    echo! add(2, 3);
end
```

### الخطوة 1: Lexer: `nawa tokens add.nw`

تُقسَّم الحروف إلى كلمات، ومع كل منها موضعها (سطر:عمود):

```
1:1 Keyword import
1:8 Ident Nawa
1:12 Dot
1:13 Ident IO
1:15 Semicolon
3:1 Keyword function
3:10 Ident add
```

### الخطوة 2: Parser: `nawa tree add.nw`

تصير الـ tokens شجرة (AST). لاحظ أن `a + b` صارت `(Add (name a) (name b))`:

```
(3 function add ... (type Int) [] [(4 return (Add (name a) (name b)))] ...)
(7 function main ... [(8 macro echo! (call (name add) (int 2) (int 3)))] ...)
```

### الخطوة 3: Checker

يتأكد من سلامة كل نوع **قبل التشغيل**. فلو كتبت `var n as Int = "five";`:

```
e.nw:3:5: error: n: expected Int, found String
  |
3 |     var n as Int = "five";
  |     ~~~~~~~~~~~~~~~~~~~~~~
```

ويسجّل أيضًا ملاحظات للمرحلة التالية (مثل «يجب فحص أن هذه القيمة ضمن مدى `Byte`»).

### الخطوة 4: NIR: `nawa ir add.nw`

هذا **قلب المترجم**: صورة بسيطة، لكل قيمة فيها نوع، ولا شيء ضمني.

```
fn add(%0: i64, %1: i64) -> i64
  locals $a: i64, $b: i64
b0:
  store $a, %0
  store $b, %1
  %2 = load $a
  %3 = load $b
  %4 = add.i64 %2, %3
  ret %4

fn main() -> void
b0:
  %0 = const.i64 2
  %1 = const.i64 3
  %2 = call add(%0, %1)
  native Console.writeLine(%2)
  ret
```

`%2` تعني register، و `$a` متغير محلي، و `b0` تعني basic block.

**العقود** هنا تعليمات عادية. فالدالة `half` التي عليها `requires n % 2 == 0` و `ensures result * 2 == n` تنتج:

```
  %5 = eq.i64 %3, %4
  require %5
  ...
  %13 = eq.i64 %11, %12
  ensure %13
  ret %14
```

### الخطوة 5: LLVM IR: `nawa build add.nw --emit-llvm`

وصارت `a + b` نفسها:

```
%t1 = call {i64, i1} @llvm.sadd.with.overflow.i64(i64 %r2, i64 %r3)
%t2 = extractvalue {i64, i1} %t1, 1
br i1 %t2, label %bad3, label %good3
bad3:
  store i64 4, ptr @nawa_at
  call void @nawa_rt_fail(ptr @s1, i64 16, i64 4)
```

أي أن الـ overflow **خطأ برقم السطر** لا نتيجة خاطئة بصمت. وهو السلوك نفسه على الـ VM.

### الخطوة 6: clang

يأخذ ملف `.ll` ومعه الـ runtime، وينتج البرنامج. لا يوجد ربط بمكتبة LLVM: نكتب **نصًا** فقط.

## الـ runtime: ما يدخل في كل برنامج

| الملف | وظيفته |
|---|---|
| `runtime/lib.rs` | النصوص والمجموعات والطباعة والأخطاء والملفات |
| `runtime/heap.rs` | الذاكرة و الـ garbage collector |
| `runtime/green.rs` و `context.rs` | الـ green threads وتبديل الـ stacks |

**الـ GC:** من نوع mark-and-sweep. تسجّل كل دالة المؤشرات التي تحملها في **shadow stack**. وعندما يتجاوز الحجز الحد، يعلّم الـ GC كل ما لا يزال الوصول إليه ممكنًا، ويحرر الباقي.

**رسائل الأخطاء وقت التشغيل** تعرض سطر الكود وسلسلة الاستدعاءات:

```
r.nw:3:5: error: index 5 is out of range (length 1)
  |
3 |     return a[5];
  |     ~~~~~~~~~~~~
  at get (r.nw:3)
  at main (r.nw:6)
```

## Bootstrapping: المترجم المكتوب بـ Nawa

**Bootstrapping** يعني أن تكتب اللغة مترجمها. لدينا مترجمان بالخط نفسه:

```mermaid
flowchart TD
    R["المترجم المكتوب بـ Rust"] -->|"يبني selfhost/build.nw"| A["المترجم الأول"]
    A -->|"يترجم كود Nawa نفسه"| B["second.ll ثم المترجم الثاني"]
    B -->|"يترجم كود Nawa نفسه"| C["third.ll"]
    C --> D{"second.ll = third.ll ؟"}
    D -->|"نعم، بايتًا ببايت"| OK["المترجم ثابت على نفسه"]
```

إذا كان في المترجم خطأ يغيّر ناتجه حين يبني نفسه، اختلف الملفان. ويعمل هذا الاختبار في الـ CI على Windows و Linux.

### ما المكتوب بـ Nawa وما لا يزال بـ Rust

| الجزء | بـ Nawa | بـ Rust |
|---|---|---|
| من الـ lexer حتى LLVM IR | ✅ | ✅ |
| الـ runtime و الـ GC | ❌ | ✅ |
| الـ VM والـ REPL و `nawa test` | ❌ | ✅ |
| تحويل LLVM IR إلى برنامج | `clang` | `clang` |

### `nawac` خلف الكواليس

```mermaid
flowchart TD
    Z["nawa setup (مرة واحدة)"] --> H["~/.nawa: المكتبة و runtime وإعدادات clang"]
    F["nawac program.nw"] --> T["مجلد مؤقت بجوار الناتج"]
    H --> T
    T --> IR["program.ll"]
    IR --> CL["clang"]
    CL --> OUT["البرنامج، ويُمسح المجلد المؤقت"]
```

## خريطة الملفات: إذا أردت قراءة الكود

اقرأ بهذا الترتيب. لكل ملف Rust في `src/` نظير في `selfhost/`، والتعليقات بإنجليزية بسيطة.

| المرحلة | Rust | Nawa |
|---|---|---|
| تحميل الملفات | `loader.rs` | `Loader.nw` |
| tokens | `lexer.rs` و `token.rs` | `Lexer.nw` و `Token.nw` |
| الشجرة | `parser.rs` و `ast.rs` | `Parser.nw` و `Ast.nw` |
| macros | `expand.rs` | `Expand.nw` |
| التبسيط | `desugar.rs` و `generics.rs` و `namespaces.rs` | `Desugar.nw` و `Generics.nw` و `Namespaces.nw` |
| فحص الأنواع | `checker.rs` | `Checker.nw` و `Body.nw` و `Rules.nw` و `Ty.nw` و `Flow.nw` |
| بعد الفحص | `templates.rs` | `Prepare.nw` |
| NIR | `nir/lower.rs` و `nir/mod.rs` | `Lower.nw` و `Nir.nw` |
| LLVM | `llvm/mod.rs` | `Llvm.nw` |
| رسائل الأخطاء | `diagnostics.rs` | `Report.nw` |
| التشغيل | `vm.rs` و `nir/bytegen.rs` | لا يوجد |

## ماذا نعدّل عند إضافة ميزة جديدة؟

1. الـ lexer والـ parser (إذا كان هناك syntax جديد).
2. الـ checker (القواعد ورسائل الأخطاء).
3. الـ NIR lowering، ومعه الـ backends (bytecode و LLVM).
4. **الشيء نفسه** في `selfhost/`، وإلا اختلف المترجمان.
5. مثال في الدليل، وسطر في `tests/all_features`.

هذا ثمن وجود مترجمين: تُكتب كل ميزة مرتين. وفي المقابل تكشف المقارنة بينهما الأخطاء.

## كيف نتأكد من صحة العمل

| الاختبار | ما يقارنه |
|---|---|
| نحو 180 اختبارًا | قواعد اللغة، ورسائل الأخطاء، وأمثلة الدليل |
| `tests/all_features` | برنامج يضم كل الميزات، ويجب أن يطابق ناتجه الملف المتوقع |
| `tests/selfhost.rs` | المترجم المكتوب بـ Nawa مقابل المترجم المكتوب بـ Rust، والـ bootstrapping |
| `NAWA_CHECK_BUILD=1` | البرنامج المبني native مقابل الـ VM |
| CI | كل ذلك على Windows و Linux |
