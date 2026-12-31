# بيانات التوثيق

[English](../en/DOCUMENTATION-METADATA.md) | [العربية](DOCUMENTATION-METADATA.md)

أمر للمطورين يقرأ ملفًا واحدًا ويكتب بصيغة JSON ما توثّقه [تعليقات التوثيق](DOCUMENTATION-COMMENTS.md) فيه.
وهو اختياري، فتشغيل البرامج وبناؤها لا يقومان بشيء من ذلك.

```text
nawa selfhost/docs.nw file.nw
nawa selfhost/docs.nw --validate file.nw
```

يخرج برمز 1 إذا تعذّرت قراءة الملف أو تحليله، وبرمز 2 إذا كانت المعاملات خاطئة. ويُحلَّل الملف وحده: فلا
تُتبع الـ imports ولا تُفحص الأنواع.

## الصيغة، الإصدار 1

| المفتاح | المعنى |
| --- | --- |
| `format` | `"nawa-doc-metadata"` |
| `version` | `1`، ويزيد إذا كان التغيير قد يعطّل قارئًا |
| `file` | المسار كما أُعطي |
| `declarations` | كل التعريفات، موثّقة كانت أو لا، بترتيب كتابتها |
| `orphans` | التعليقات التي لا توثّق شيئًا: `reason` (‏`trailing` أو `detached`) و `raw` و `range` |
| `warnings` | مع `--validate` فقط: `declaration` و `message` |

ولكل تعريف:

| المفتاح | المعنى |
| --- | --- |
| `id` | النوع والاسم الكامل، والمكرر يأخذ `#2` ثم `#3` |
| `kind` | `function` و `method` و `constructor` و `class` و `interface` و `record` و `struct` و `native record` و `enum` و `enum member` و `enum case` و `extension` و `property` و `field` و `static field` و `constant` و `type` و `macro` و `test` و `external function` و `native function` |
| `name` و `qualifiedName` و `owner` | ‏`owner` هو الـ class أو الـ record أو الـ enum أو الـ interface أو النوع الموسَّع، أو فارغ |
| `visibility` | ‏`public` أو `private` أو `protected` للأعضاء، وفارغ في غيرها |
| `signature` | الرأس كما كُتب دون attributes أو تعليقات، مع توحيد المسافات |
| `source` | المدى من أول رمز (مع الـ attributes) حتى نهاية الرأس |
| `doc` | ‏`null` أو الكائن الموصوف أدناه |

‏`doc`: ‏`style` (‏`line` أو `block`)، و `raw` (التعليق كما كُتب وأسطره موصولة بـ `\n`)، و `text` (دون علامات
التعليق)، و `brief`، و `detailed`، و `params` (‏`name` و `description`)، و `returns`، و `tags` (كلها بترتيبها:
`name` و `text`)، و `range`.

المدى `{"start": place, "end": place}` نصف مفتوح. وفي كل موضع `line` و `column` (من 1، والأعمدة بالحروف)، و
`utf16Column` (من 1)، و `byte` (الإزاحة في الملف من 0)، كما يحسبها [`SourceMap`](SOURCE-LOCATIONS.md). ومع
نهايات الأسطر CRLF لا يختلف إلا `byte`.

لا تظهر في الناتج أرقام التعبيرات الداخلية للمترجم، ولا يُنتظر أن يبقى `id` كما هو إذا تغيّر اسم التعريف.

## بيانات المصدر وبيانات وقت التشغيل

هذه بيانات على مستوى **المصدر** فقط. لا يُخزَّن شيء من التوثيق في NIR (وما يزال إصداره 5) ولا في الـ modules
ولا في الملفات التنفيذية، مع `--no-source` أو بدونه، ولا توجد reflection API. وأي بيانات في وقت التشغيل تحتاج
أولًا إلى وثيقة تصميم مستقلة.

## طريقة العمل

يعلّم `Lexer.keep()` أجزاء التعليقات بـ `doc` و `docblock`، ويسجّل `Parser.note()` موضع رأس كل تعريف، ثم يجمع
`selfhost/DocComments.nw` بينهما. لا يوجد lexer أو parser ثانٍ، ولم تكبر الشجرة النحوية.

## التكلفة المقاسة

على Linux بمعالجين، مقارنةً بالـ commit السابق:

| القياس | النتيجة |
| --- | --- |
| ‏LLVM IR الناتج لـ `selfhost/nawac.nw` | مطابق تمامًا |
| زمن الـ front end وأقصى ذاكرة للبرنامج نفسه | لا فرق يتجاوز التذبذب (نحو 12-14 ثانية و 320 MB) |
| قراءة وتحليل ملف من 10,252 سطرًا على الـ VM | لا فرق يتجاوز التذبذب (1.7 و 3.9 ثانية) |
| استخراج بيانات ذلك الملف (650 تعريفًا منها 342 موثّقًا) على الـ VM | ‏6.7 ثانية |
| حجم الـ front end للمترجم | ‏+16,776 بايت (0.15%) |
| حجم البرامج المبنية | لم يتغير (الـ IR نفسه) |

## القيود

ملف واحد في كل مرة، ولا روابط بين التعريفات، ولا HTML، ولا language server، ولا مدير حزم.
