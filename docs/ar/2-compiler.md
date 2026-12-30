# المترجم من جوه: بيشتغل إزاي

> **مؤرشف:** سجل تاريخي لا يُحدَّث، وقد يصف سلوكًا قديمًا. الحالي في [الفهرس](INDEX.md).

## الصورة الكبيرة

المترجم عبارة عن **خط إنتاج (pipeline)**: كل مرحلة بتاخد شكل من البرنامج وتطلّع شكل أقرب للآلة.

```mermaid
flowchart TD
    S["ملف .nw"] --> L["Loader: يجمع الملفات والمكتبة"]
    L --> X["Lexer: حروف إلى tokens"]
    X --> P["Parser: tokens إلى شجرة AST"]
    P --> M["Expand: يفرد الـ macros"]
    M --> G["Generics و Desugar: يبسّط"]
    G --> C["Checker: يفحص الأنواع"]
    C --> N["Lowering: إلى NIR"]
    N --> B["bytecode"]
    N --> I["LLVM IR (نص)"]
    B --> V["VM: nawa file.nw"]
    I --> K["clang + runtime"]
    K --> E["برنامج native"]
```

**أهم فكرة:** كل اللي قبل NIR مشترك. بعد NIR طريقين: تشغيل فوري على الـ VM، أو برنامج native. ولازم الاتنين يدّوا **نفس النتيجة**.

## مثال واحد ماشي في الخط كله

```
import Nawa.IO;

function add(a as Int, b as Int) as Int
    return a + b;
end

function main() as Void
    echo! add(2, 3);
end
```

### 1) Lexer: `nawa tokens add.nw`

الحروف بتتقسم لكلمات، وكل واحدة معاها مكانها (سطر:عمود):

```
1:1 Keyword import
1:8 Ident Nawa
1:12 Dot
1:13 Ident IO
1:15 Semicolon
3:1 Keyword function
3:10 Ident add
```

### 2) Parser: `nawa tree add.nw`

الـ tokens بتبقى شجرة (AST). لاحظ إن `a + b` بقت `(Add (name a) (name b))`:

```
(3 function add ... (type Int) [] [(4 return (Add (name a) (name b)))] ...)
(7 function main ... [(8 macro echo! (call (name add) (int 2) (int 3)))] ...)
```

### 3) Checker

بيتأكد إن كل نوع مظبوط **قبل التشغيل**. لو كتبت `var n as Int = "five";`:

```
e.nw:3:5: error: n: expected Int, found String
  |
3 |     var n as Int = "five";
  |     ~~~~~~~~~~~~~~~~~~~~~~
```

وكمان بيسجّل ملاحظات للمرحلة اللي بعده (زي "القيمة دي لازم تتفحص إنها في مدى `Byte`").

### 4) NIR: `nawa ir add.nw`

ده **قلب المترجم**: شكل بسيط، كل قيمة فيه ليها نوع، ومفيش أي حاجة ضمنية.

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

`%2` يعني register، و `$a` متغير محلي، و `b0` يعني basic block.

**العقود** هنا بتبقى تعليمات عادية. دالة `half` عليها `requires n % 2 == 0` و `ensures result * 2 == n` بتطلع:

```
  %5 = eq.i64 %3, %4
  require %5
  ...
  %13 = eq.i64 %11, %12
  ensure %13
  ret %14
```

### 5) LLVM IR: `nawa build add.nw --emit-llvm`

نفس `a + b` بقت:

```
%t1 = call {i64, i1} @llvm.sadd.with.overflow.i64(i64 %r2, i64 %r3)
%t2 = extractvalue {i64, i1} %t1, 1
br i1 %t2, label %bad3, label %good3
bad3:
  store i64 4, ptr @nawa_at
  call void @nawa_rt_fail(ptr @s1, i64 16, i64 4)
```

يعني الـ overflow **خطأ برقم السطر** مش نتيجة غلط في صمت. ده السلوك نفسه في الـ VM.

### 6) clang

بياخد ملف `.ll` ومعاه الـ runtime، ويطلّع البرنامج. مفيش ربط بمكتبة LLVM: بنكتب **نص** وبس.

## الـ runtime: اللي بيدخل جوه كل برنامج

| الملف | شغلته |
|---|---|
| `runtime/lib.rs` | النصوص والمجموعات والطباعة والأخطاء والملفات |
| `runtime/heap.rs` | الذاكرة و الـ garbage collector |
| `runtime/green.rs` و `context.rs` | الـ green threads وتبديل الـ stacks |

**الـ GC:** من نوع mark-and-sweep. كل دالة بتسجّل المؤشرات اللي شايلاها في **shadow stack**. لما الحجز يعدّي الحد، الـ GC بيعلّم كل اللي لسه حد يقدر يوصله، ويحرّر الباقي.

**رسائل الأخطاء وقت التشغيل** بتعرض سطر الكود وسلسلة النداءات:

```
r.nw:3:5: error: index 5 is out of range (length 1)
  |
3 |     return a[5];
  |     ~~~~~~~~~~~~
  at get (r.nw:3)
  at main (r.nw:6)
```

## Bootstrapping: المترجم المكتوب بـ Nawa

**Bootstrapping** يعني اللغة تكتب المترجم بتاعها. عندنا مترجمين بنفس الخط:

```mermaid
flowchart TD
    R["المترجم المكتوب بـ Rust"] -->|"يبني selfhost/build.nw"| A["المترجم الأول"]
    A -->|"يترجم كود Nawa نفسه"| B["second.ll ثم المترجم التاني"]
    B -->|"يترجم كود Nawa نفسه"| C["third.ll"]
    C --> D{"second.ll = third.ll ؟"}
    D -->|"أيوه، بايت ببايت"| OK["المترجم ثابت على نفسه"]
```

لو المترجم فيه غلطة بتغيّر ناتجه لما يبني نفسه، الملفين هيختلفوا. الاختبار ده شغال في الـ CI على Windows و Linux.

### إيه اللي بـ Nawa وإيه اللي لسه بـ Rust

| الجزء | بـ Nawa | بـ Rust |
|---|---|---|
| من الـ lexer لحد LLVM IR | ✅ | ✅ |
| الـ runtime و الـ GC | ❌ | ✅ |
| الـ VM والـ REPL و `nawa test` | ❌ | ✅ |
| تحويل LLVM IR لبرنامج | `clang` | `clang` |

### `nawac` خلف الكواليس

```mermaid
flowchart TD
    Z["nawa setup (مرة واحدة)"] --> H["~/.nawa: المكتبة و runtime وإعدادات clang"]
    F["nawac program.nw"] --> T["فولدر مؤقت جنب الناتج"]
    H --> T
    T --> IR["program.ll"]
    IR --> CL["clang"]
    CL --> OUT["البرنامج، والفولدر المؤقت يتمسح"]
```

## خريطة الملفات: لو عايز تقرا الكود

اقرا بالترتيب ده. كل ملف Rust في `src/` ليه نظير في `selfhost/`، والكومنتات بإنجليزي بسيط.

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
| التشغيل | `vm.rs` و `nir/bytegen.rs` | مفيش |

## لما نضيف ميزة جديدة، بنلمس إيه؟

1. الـ lexer والـ parser (لو فيه syntax جديد).
2. الـ checker (القواعد ورسائل الأخطاء).
3. الـ NIR lowering، ومعاه الـ backends (bytecode و LLVM).
4. **نفس الكلام** في `selfhost/`، وإلا المترجمين يختلفوا.
5. مثال في الدليل، وسطر في `tests/all_features`.

ده تمن إن عندنا مترجمين: كل ميزة بتتكتب مرتين. في المقابل، المقارنة بينهم بتمسك الأخطاء.

## إزاي بنتأكد إن الشغل صح

| الاختبار | بيقارن إيه |
|---|---|
| حوالي 180 اختبار | قواعد اللغة، ورسائل الأخطاء، وأمثلة الدليل |
| `tests/all_features` | برنامج فيه كل الميزات، ناتجه لازم يطابق الملف المتوقع |
| `tests/selfhost.rs` | المترجم بـ Nawa قدام المترجم بـ Rust، والـ bootstrapping |
| `NAWA_CHECK_BUILD=1` | البرنامج المبني native قدام الـ VM |
| CI | كل ده على Windows و Linux |
