# Glossary

[English](GLOSSARY.md) | [العربية](../ar/GLOSSARY.md)

| Term | العربية | Meaning |
| --- | --- | --- |
| Front end | الواجهة الأمامية | reads and checks the source |
| Back end | الواجهة الخلفية | produces what runs |
| VM | الآلة الافتراضية | runs NAWA bytecode |
| Native build | البناء الأصلي | an executable made through LLVM |
| NIR | التمثيل الوسيط | the form between checking and running |
| Bootstrap | التمهيد الذاتي | the compiler building itself |
| Garbage collector (GC) | جامع القمامة | frees managed memory |
| Ownership | الملكية | one owner releases the resource |
| Move | النقل | ownership goes to another name or function |
| Borrow | الاستعارة | temporary access without owning |
| View | العرض المستعار | the borrowed access itself |
| Release | التحرير | giving the memory back |
| Contract | العقد | `requires`, `ensures`, `invariant` |
| Fatal error | خطأ قاتل | stops the program; cannot be caught |
| Exception | استثناء | thrown and caught |
| Nullable | يقبل null | a type written `T?` |
| Narrowing | تضييق النوع | a check that makes a type more precise |
| Definite assignment | التهيئة المؤكدة | every path gives a value before a read |
| Drop flag | علامة التحرير | a run-time flag saying whether to release |
| FFI | الربط الخارجي | calling C |
| Green thread | خيط خفيف | a task scheduled by the runtime |
| Undefined behaviour | سلوك غير معرف | nothing is promised |
