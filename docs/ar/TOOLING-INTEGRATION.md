# ربط الأدوات

[English](../en/TOOLING-INTEGRATION.md) | [العربية](TOOLING-INTEGRATION.md)

ما تستطيع أداة (محرر أو language server أو linter) استخدامه اليوم، دون ارتباط بمحرر معين. **لا نَعِد بـ API
ثابت**: المترجم كود مصدري في `selfhost/`، وقد تتغير الـ classes فيه.

## ما يمكن استخدامه

| الحاجة | اليوم |
| --- | --- |
| الإبلاغ عن خطأ في ملف | شغّل `nawa` واقرأ `path:line:column: error: message` وسطور `note:` |
| الـ tokens ومداها | `Lexer` و `Token` (`line` و `column` و `to`) |
| كل حرف (لأداة تنسيق) | `Lexer.keep()` ثم `Lexer.pieces` |
| byte offsets وأعمدة UTF-16 | `SourceMap` في `selfhost/Source.nw`؛ يرمي `PositionError` لموضع ليس في النص |
| التعريفات وتوثيقها | `nawa selfhost/docs.nw file.nw` ([JSON، الإصدار 1](DOCUMENTATION-METADATA.md)) |
| هل المدخل مكتمل؟ | `nawa-front more <file>`: رمز الخروج 3 (في كود) أو 4 (في نص أو تعليق) |

`selfhost/positions.nw` مثال صغير يطبع مدى الـ tokens وأجزاء ملف. وهو أداة للاختبارات، لا أمر من أوامر
`nawa`.

## قواعد للأداة

- استخدم المواضع و `SourceMap`؛ ولا تقرأ جداول المترجم الجانبية ولا أرقام التعبيرات، فهي داخلية وتتغير بين
  المراحل.
- نص التقرير للبشر، وقد تتغير كلماته؛ فلا تعتمد على مطابقتها.
- الأعمدة code points تبدأ من 1. حوّلها لبروتوكولك.

## الناقص لـ language server (لم يُصمَّم هنا)

مدى لأسماء الأنواع والتعريفات، وأكثر من خطأ في التشغيلة، وصيغة تقرير تقرأها الآلة، وفحص نص غير محفوظ على
القرص (أقربها وضع الـ session في الـ REPL)، و incremental parsing.
