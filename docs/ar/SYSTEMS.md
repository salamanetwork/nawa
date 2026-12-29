# ‏NAWA Systems

ميزات الأنظمة: أنواع بأحجام محددة، وذاكرة يدوية، واستدعاء C. **للبرامج المبنية فقط** (`nawa build` أو `nawac`)، على x86-64 ‏Windows و Linux. الـ VM والـ REPL يرفضانها برسالة. تنفيذها في واجهة Nawa وحدها.

## 1. الأنواع الـ native

```
import Nawa.Types.*;

native record Header(kind as Byte, size as UnsignedInteger32);
```

`native record` هو `record` عادي (حقوله تُعطى مرة، ويقارن ويطبع بقيمته) لكن حقوله لها حجم، وتخطيطه تخطيط C.

| النوع | الحجم = المحاذاة |
| --- | --- |
| `Bool` و `Byte` و `Int8` و `AnsiCharacter` | 1 |
| `Short` و `Word` و `WideCharacter` | 2 |
| `Int32` و `UnsignedInteger32` و `Float32` و `Char` | 4 |
| `Int` و `UnsignedInteger64` و `Float` | 8 |

- كل حقل على محاذاته، وحجم الـ record مضاعف لأكبر محاذاة فيه.
- ممنوع: `String` و `Array` والـ classes وأي نوع `?`، و record بلا حقول أو بـ `of` أو يحوي نفسه.
- `Int8` جديد: من -128 إلى 127، ويعمل كنوع عددي عادي في الـ VM أيضًا.

```
Memory.sizeOf of Header()           // 8
Memory.alignOf of Header()          // 4
Memory.offsetOf of Header("size")   // 4
```

هي أرقام تُحسب وقت البناء. لا تقبل نوعًا عامًا `T`.

الاختبار: `tests/native.rs` يقارن التخطيط ببرنامج C (`tests/native/layout.c`) على النظامين.
