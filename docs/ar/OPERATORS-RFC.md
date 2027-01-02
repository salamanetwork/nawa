# ‏RFC: عوامل أنواع البرنامج

[English](../en/OPERATORS-RFC.md) | [العربية](OPERATORS-RFC.md)

الحالة: معتمد بتكليف يناير 2027 (المرحلة M7) ومنفَّذ في الـ front end المكتوب بـ NAWA.

## الصيغة

```nawa
import Nawa.IO;

record Money(cents as Int)
    operator +(other as Money) as Money
        return new Money(self.cents + other.cents);
    end

    operator compare(other as Money) as Int
        return self.cents - other.cents;
    end
end

function main(args as Array of String) as Void
    var five = new Money(500);
    var two = new Money(200);
    echo! (five + two).cents;
    echo! two < five;
end
```

```text
700
true
```

يكتبها الـ class في جزء `public`، ويكتبها الـ record بجانب دواله. و `operator` كلمة في هذا الموضع فقط.

| المكتوب | ما يعمل | ما يعطيه |
| --- | --- | --- |
| `a + b` و `a - b` و `a * b` و `a / b` و `a % b` | ‏`operator +` `-` `*` `/` `%` في class الـ `a` | ما يعلنه |
| `-a` | ‏`operator -()` | ما يعلنه |
| `a < b` و `<=` و `>` و `>=` | ‏`operator compare` في class الـ `a` | ‏`Bool` من إشارة الـ `Int` |

## القواعد

- **الطرف الأيسر يقرر.** لا بحث في الطرفين ولا تحويل لأي منهما، فلا يوجد أبداً اختيار بين دالتين.
  ‏`money * 3` تعمل، و `3 * money` لا.
- **واحد من كل عامل في الـ class.** لا overloading بنوع الطرف الأيمن.
- **العوامل المدمجة لم تتغير،** وكذلك الأولوية وترتيب التنفيذ: الأيسر ثم الأيمن ثم الاستدعاء.
- **العامل method:** له `requires` و `ensures`، ويورَّث، ويعمل method الـ class الفعلي للـ object.
- **لا يرمي خطأ** ولا يأخذ معاملات أنواع خاصة به. وعوامل الـ class العام تستعمل أنواع الـ class.

## غير مشمول

- ‏`==` و `!=` يحتفظان بمعناهما (الـ record يقارن بالمحتوى)، حتى تتفق معهما الـ maps والـ sets و `contains`.
  فلا يعيد نوع تعريف المساواة.
- ‏`a += b`: اكتب `a = a + b`.
- الفهرسة، وعوامل الـ bits والإزاحة، و `**`، والتحويلات، والعوامل عبر interface، وفي دالة عامة، أو المضافة
  بـ `extend`.

## الإسناد المركّب

تستعمل `+=` و `-=` و `*=` و `/=` و `%=` الـ operator الخاص بالـ class: فـ `a += b` هي `a = a + b`.
يُقرأ الطرف الأيسر مرة ويُكتب مرة، ويجب أن يكون متغيراً أو حقلاً؛ أما عنصر المصفوفة أو نتيجة استدعاء
فاكتبها صراحةً.
