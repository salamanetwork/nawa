# NetAudit

[English](README.md) | [العربية](README.ar.md)

برنامج صغير مكتوب بـ Nawa بيفحص ملفات إعدادات شبكة، ويطلّع تقرير JSON. هو **التطبيق المرجعي** لاختبار اللغة.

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

## اللي بيكتشفه

| kind | المعنى |
|---|---|
| `address` و `mask` | عنوان أو mask غلط |
| `network-address` و `broadcast-address` | العنوان هو عنوان الشبكة نفسها أو الـ broadcast |
| `duplicate-address` | نفس العنوان في مكانين |
| `overlap` | interface-ين على نفس الجهاز في نفس الشبكة |
| `duplicate-device` و `duplicate-interface` | اسم متكرر |
| `syntax` | سطر مش مفهوم |

الـ exit code: ‏0 سليم، 1 فيه مشاكل، 2 البرنامج ما قدرش يشتغل.

ده شكل ملفات مبسّط، مش صيغة إعدادات Cisco أو غيرها.

## اللي كشفه عن اللغة

- `var s as Set of String = [];` مرفوض (لازم `new Set of String()`)، ورسالة الخطأ بتشاور على سطر الـ `class` وبتتكلم عن `Array`.
- حساب الـ subnet اتعمل بالقسمة والباقي.
