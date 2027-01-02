# معمارية الـ Backend

[English](../en/BACKEND.md) | [العربية](BACKEND.md)

## اليوم

```
source -> lexer/parser -> expand, generics, Pointers, desugar, checker -> Lower -> NIR
NIR -> ModuleWriter -> VM (Rust)
NIR -> Llvm.nw -> LLVM IR -> clang + runtime (Rust) -> executable
```

- الواجهة المرجعية مكتوبة بـ NAWA في `selfhost/`. ‏NIR موصوف في [NIR](NIR.md) و `selfhost/Nir.nw`.
- الـ backend يستلم `Code` (دوال) و `Shape` (أوصاف الأنواع)، ولا يقرأ الـ AST.
- ميزات الأنظمة في LLVM وحده، على x86-64 ‏Windows و Linux.

## حدود الـ Backend Interface المطلوبة

لا توجد واجهة صريحة بعد. ما يعتمد عليه `Llvm.nw` اليوم ويلزم أي backend آخر:

- تمثيل كل kind (الحجم، هل هو مرجع GC، عدد خانات الحقل).
- roots للـ GC (shadow stack).
- نداءات الـ runtime (`nawa_rt_*`).
- الأخطاء وتتبع النداءات.

أول جزء من طبقة target موجود: `selfhost/Target.nw` (أحجام الأنواع والمحاذاة، ونوع العنوان والـ Slice). ما زال عرض العنوان مكتوبًا `i64` في تعليمات `Llvm.nw` نفسها، و `Int` في `Pointers.nw`: يتحرك مع استخراج الواجهة.

## الترتيب (كما في [ROADMAP](ROADMAP.md))

| | |
| --- | --- |
| 6.1 | Backend Interface و Runtime ABI (roots، نداءات، أخطاء)، و PoC |
| 6.2 | ‏backend ‏x86-64 |
| 6.3 | ELF و PE/COFF writers، والربط بـ linker موجود |
| 6.4 | نقل الـ runtime و VM و GC تدريجيًا إلى NAWA |
| 6.5 | linker خاص، ومعماريات أخرى، و debug info |

الـ linker الخاص مشروع منفصل لا يعطل 6.2 ولا 6.4. ‏LLVM يبقى اختياريًا.

## ‏NMBA: اتجاه تعدد الـ back ends

المعرّف: NMBA. الحالة: **مقترح (تسجيل الاتجاه فقط). لا يُصرَّح بأي back end آخر.**

‏NMBA هو الاتجاه بعيد المدى لعدة back ends خلف front end واحد و NIR. والموجود اليوم هو الـ VM ومسار LLVM. وأي
back end إضافي يبدأ من الواجهة الناقصة المذكورة أعلاه (الجذور والنداءات والأخطاء والتمثيل). ومصنِّف الـ ABI
الداخلي معلم مستقل اسمه `NMBA-ABI` في [خارطة الطريق](ROADMAP.md).
