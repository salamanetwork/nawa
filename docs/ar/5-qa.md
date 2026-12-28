# لو حد سألك: أسئلة وأجوبة وقاموس

## الإجابة في 30 ثانية

> Nawa لغة statically typed و object-oriented بتركّز على Programming by Contract.
> بتشتغل interpreted على VM، أو compiled لـ native عن طريق LLVM.
> والمترجم مكتوب مرتين: بـ Rust، وبـ Nawa نفسها وبيقدر يبني نفسه.

## أسئلة متوقعة

**إيه اللي يميزها؟** العقود جزء من اللغة (`requires` و `ensures` و `invariant`)، و null safety، وعمليات بتقف بخطأ بدل ما تطلّع نتيجة غلط (overflow مثلاً).

**interpreter ولا compiler؟** الاتنين، من نفس الـ NIR.

**بتستخدم LLVM إزاي؟** بتكتب LLVM IR كنص، و `clang` بيحوّله. مفيش ربط بمكتبة LLVM.

**إيه NIR؟** الـ intermediate representation بتاعنا: آخر شكل فيه معنى Nawa قبل ما نروح للـ VM أو LLVM.

**إزاي الذاكرة بتتنضف؟** garbage collector من نوع mark-and-sweep، والمؤشرات الحية معروفة من shadow stack. ومعاه `defer` و `Memory.collect()`.

**فيه threads؟** green threads بـ `spawn` و channels، على نواة واحدة، وترتيبها ثابت في كل تشغيل.

**إيه يعني self-hosting؟** المترجم مكتوب باللغة اللي بيترجمها.

**إزاي تعرف إن المترجم المكتوب بـ Nawa صح؟** بنقارنه بمترجم Rust، وبنخليه يبني نفسه مرتين ونتأكد إن الناتج متطابق.

**مين بنى مين الأول؟** مترجم Rust هو الـ stage0. بيبني مترجم Nawa، وده بيبني نفسه.

**ينفع للإنتاج؟** لسه لأ. مشروع تعليمي وشخصي، من غير مكتبات خارجية ولا استخدام حقيقي طويل.

## قاموس المصطلحات

| المصطلح | معناه |
|---|---|
| token | أصغر كلمة في الكود: اسم، رقم، رمز |
| lexer | بيقسم الحروف لـ tokens |
| parser | بيرتّب الـ tokens في شجرة |
| AST | الشجرة دي (Abstract Syntax Tree) |
| macro | كود بيولّد كود وقت الترجمة |
| desugar | تحويل الاختصارات لشكلها الأساسي |
| type checker | فاحص الأنواع |
| lowering | النزول من شكل عالي لشكل أبسط |
| IR | تمثيل وسيط بين اللغة والآلة |
| basic block | جمل ورا بعض من غير قفز في النص |
| register | خانة لقيمة مؤقتة |
| backend | الجزء اللي بيطلّع الناتج (bytecode أو LLVM) |
| bytecode | تعليمات للـ VM |
| runtime | كود مساعد جوه كل برنامج |
| GC | تنضيف الذاكرة التلقائي |
| monomorphization | نسخة من الدالة العامة لكل نوع |
| bootstrapping | اللغة تبني مترجمها |
| fixed point | المترجم لما يبني نفسه يطلّع نفس الناتج |
| CI | اختبارات بتتشغّل لوحدها على GitHub مع كل push |
