# معمارية الـ Backend

## اليوم

```
source -> lexer/parser -> expand, generics, Pointers, desugar, checker -> Lower -> NIR
NIR -> ModuleWriter -> VM (Rust)
NIR -> Llvm.nw -> LLVM IR -> clang + runtime (Rust) -> executable
```

- الواجهة المرجعية مكتوبة بـ NAWA في `selfhost/`. ‏NIR موصوف في [NIR](../NIR.md) و `selfhost/Nir.nw`.
- الـ backend يستلم `Code` (دوال) و `Shape` (أوصاف الأنواع)، ولا يقرأ الـ AST.
- ميزات الأنظمة في LLVM وحده، على x86-64 ‏Windows و Linux.

## حدود الـ Backend Interface المطلوبة

لا توجد واجهة صريحة بعد. ما يعتمد عليه `Llvm.nw` اليوم ويلزم أي backend آخر:

- تمثيل كل kind (الحجم، هل هو مرجع GC، عدد خانات الحقل).
- roots للـ GC (shadow stack).
- نداءات الـ runtime (`nawa_rt_*`).
- الأخطاء وتتبع النداءات.

الخطوة 6.1: استخراج هذه القرارات من `Llvm.nw` إلى طبقة **target** (ومعها Target Data Layout)، ثم PoC ‏backend ‏x86-64 صغير. ‏LLVM يبقى.

## لاحقًا

ELF و PE/COFF writers، ثم linker منفصل، ثم نقل الـ runtime والـ GC تدريجيًا إلى NAWA.
