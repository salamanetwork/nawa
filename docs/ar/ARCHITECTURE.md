# معمارية المترجم والـ runtime

[English](../en/ARCHITECTURE.md) | [العربية](ARCHITECTURE.md)

## مترجمان

| | الواجهة المكتوبة بـ NAWA (‏`selfhost/`) | الواجهة المكتوبة بـ Rust (‏`src/`) |
| --- | --- | --- |
| الدور | المرجع، وكل الميزات الجديدة | ‏Stage 0: تبني أول `nawa-front`، وللمقارنة |
| تُستعمل | افتراضيًا | فقط مع `--legacy-front` |

الـ VM والـ native runtime وقارئ الـ module مكتوبة بـ Rust بلا crates خارجية.

## من المصدر إلى التنفيذ على الـ VM

```mermaid
flowchart LR
    subgraph front["الواجهة المكتوبة بـ Nawa"]
        direction TB
        S[".nw files"] --> L["Loader"] --> P["Lexer / Parser<br>AST"] --> F["passes and checker"] --> N["NIR"]
    end
    subgraph run["وقت التشغيل بـ Rust"]
        direction TB
        M["module (text)"] --> R["read, check"] --> B["bytecode"] --> V["VM + GC"]
    end
    front --> run
```

## من المصدر إلى برنامج native

```mermaid
flowchart LR
    N["NIR"] --> I["Llvm.nw<br>LLVM IR"] --> C["clang"] --> E["executable"]
    RT["runtime/ (Rust static library<br>embedded in nawa)"] --> C
```

## المراحل بترتيبها الفعلي

‏`selfhost/Loader.nw` (‏`link`):

| # | المرحلة | الملف | ما تفعله |
| --- | --- | --- | --- |
| 1 | التحميل والـ parsing | `Loader`، `Lexer`، `Parser`، `Ast` | الملفات والمكتبة في شجرة واحدة، ولكل تعبير هوية (`ExprId`) |
| 2 | الـ macros | `Expand` | توسيع hygienic |
| 3 | الامتدادات | `Extends` | `extend function` |
| 4 | الربط | `Bindings` | `let`/`auto`/`mut` والتهيئة المؤكدة والتحذيرات |
| 5 | أسماء الأنواع | `Namespaces` | الأسماء الخاصة للملفات المستوردة |
| 6 | الملكية | `Owned` | قواعد الملكية والاستعارة، وإعادة كتابة إلى كود عادي مع `defer` |
| 7 | الشبكات | `Grids` | أنواع المصفوفات المستطيلة |
| 8 | generics | `Generics` | نسخة لكل مجموعة أنواع |
| 9 | أحجام الشبكات | `Grids` | إكمال تعريفات المستطيلة |
| 10 | مؤشرات native | `Pointers` | classes المؤشر و Slice |
| 11 | desugar | `Desugar` | تبسيط الباقي |
| 12 | الفحص | `Checker`، `Body`، `Classes`، `Rules`، `Types` | الأسماء والأنواع |
| 13 | lowering | `Lower`، `Nir` | NIR |
| 14 | المخرج | `ModuleWriter` أو `Llvm` | module أو LLVM IR |

حل الأسماء وفحص الأنواع في الخطوة 12. مرحلة الملكية تعمل **قبلها**، فتحل الملاك والنداءات بنفسها: بقاء الاثنين متفقين خطر معروف يغطيه تدقيق المرحلة 5.

## حدود المكونات

| الحد | ما يعبره |
| --- | --- |
| الواجهة → VM | [الـ module](NIR-MODULE.md)، ويفحصه Rust من جديد |
| الواجهة → native | نص LLVM IR، ونداءات `nawa_rt_*` |
| البرنامج → GC | الـ roots: ‏registers الـ VM أو shadow stack في الـ native |
| البرنامج → buffers مملوكة | natives إلى `src/owned.rs` خارج الـ GC |
| البرنامج → C | `external function` داخل `unsafe` |

## تحليل الملكية

```mermaid
flowchart TD
    A["AST"] --> B["walk declarations and statements"]
    B --> C{"owner moved, borrowed<br>or out of scope?"}
    C -->|breaks a rule| D["compile error"]
    C -->|ok| E["insert defer release, rewrite move and indexing"]
    E --> F["type checker"]
```

## الذاكرة وقت التشغيل

```mermaid
flowchart TD
    V["program"] --> H["GC heap: objects, arrays, strings"]
    V --> O["owned buffers<br>released by inserted code"]
    V --> U["manual blocks (unsafe, native)<br>freed by the program"]
    H --> G["collector traces from roots"]
```

انظر [نموذج الذاكرة](MEMORY-MODEL.md). الـ Tasks خيوط خفيفة على thread واحد من نظام التشغيل.

## الـ bootstrapping

```mermaid
flowchart LR
    R["nawa --legacy-front<br>(Rust, Stage 0)"] -->|builds selfhost/module.nw| F["nawa-front"]
    F -->|compiles itself| M1["module, generation 1"] -->|compiles itself| M2["generation 2 = generation 1"]
```

لأن Stage 0 يبنيه، لا يستعمل كود `selfhost/` إلا ما تقبله الواجهة القديمة. ‏`build.nw` و `nawac.nw` هما نفس المترجم لإنتاج برامج native.

## أجزاء أخرى

- **التشخيص:** ‏`src/diagnostics.rs` مشترك بين الـ VM والـ runtime فتتطابق الأخطاء.
- **REPL:** [التصميم](REPL-DESIGN.md). **مشغّل الاختبارات:** ‏`nawa test`، حالة جديدة لكل بلوك.
- **بيانات التوثيق:** ‏`selfhost/DocComments.nw` فوق `Lexer.keep()` و `Parser.note()`، وليست جزءًا من الترجمة
  ([الصيغة](DOCUMENTATION-METADATA.md)).
- **التوزيع:** ‏`tools/dist.py` ([البداية](GETTING-STARTED.md)).
- **الـ back ends:** [Backend](BACKEND.md). **ما يجب أن يتطابقا فيه:** [السلوك](SEMANTICS.md).

## مكتبات لـ C

‏`selfhost/Export.nw` يفحص `@export` ويكتب الـ header؛ و `Pointers.nw` يصنع adapter بلغة NAWA لكل export
(قيم وعناوين داخلة، ومثلها خارجة)؛ و `Llvm.nw` يكتب غلاف C و `<lib>_init` و `<lib>_shutdown` مكان `main`؛
و `runtime/library.rs` فيه الحالة والـ thread المالك وحدود الـ stack؛ و `build.rs` يسمّي الـ runtime حتى يفشل
الربط غير المتطابق. و `src/llvm/link.rs` و `selfhost/nawac.nw` يناديان Clang.

## مكتبة الـ FFI

‏`lib/Nawa/FFI.nw` كود NAWA؛ و `runtime/ffi.rs` يعمل فقط ما يحتاج bytes خام. ‏`selfhost/Pointers.nw` يكتب records
‏`ForeignSlice`، و `selfhost/Owned.nw` يحوّل `view.pointer()` المسموح إلى عنوان الـ buffer ويرفض أي استعمال آخر.
