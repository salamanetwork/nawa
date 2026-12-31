# NetAudit

[English](README.md) | [العربية](README.ar.md)

برنامج صغير مكتوب بـ Nawa يفحص ملفات إعدادات الشبكة، وينتج تقرير JSON. وهو **التطبيق المرجعي** لاختبار اللغة.

```text
nawa examples/netaudit/netaudit.nw <file.conf> [more files]
nawa build examples/netaudit/netaudit.nw -o netaudit
```

## شكل الملف

```text
device NAME
interface NAME 192.168.1.1/24
interface NAME 192.168.1.1 255.255.255.0
# comment
```

## ما يكتشفه

| kind | المعنى |
|---|---|
| `address` و `mask` | عنوان أو mask خاطئ |
| `network-address` و `broadcast-address` | العنوان هو عنوان الشبكة نفسها أو الـ broadcast |
| `duplicate-address` | العنوان نفسه في موضعين |
| `overlap` | اثنتان من الـ interfaces على الجهاز نفسه في الشبكة نفسها |
| `duplicate-device` و `duplicate-interface` | اسم متكرر |
| `syntax` | سطر غير مفهوم |

الـ exit code: ‏0 سليم، 1 توجد مشكلات، 2 تعذّر تشغيل البرنامج.

هذه صيغة ملفات مبسطة، وليست صيغة إعدادات Cisco أو غيرها.

## ما كشفه عن اللغة

- `var s as Set of String = [];` مرفوضة (يجب `new Set of String()`)، ورسالة الخطأ تشير إلى سطر الـ `class` وتتحدث عن `Array`.
- حُسب الـ subnet بالقسمة والباقي.
