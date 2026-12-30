# نظام المعاملات المتقدم

[English](../en/PARAMETER-SYSTEM.md) | [العربية](PARAMETER-SYSTEM.md)

**الحالة:** `mut` و `immut` و `by value` و `by reference` و `ref` و `params` **منفذة** في واجهة Nawa (30 ديسمبر 2026). و `take` و `borrow` و `borrow mut` لتمرير الـ buffers المملوكة في [Ownership](OWNERSHIP.md).

## `mut` و `immut`

```nawa fragment
function f(mut x, mut y as Int, immut z)
```

- ‏`mut x` بلا نوع: `Any`. ‏`mut y as Int`: كالمعامل العادي (المعاملات قابلة للتعديل أصلًا).
- ‏`immut`: لا يُعاد إسناده داخل الدالة. لا يعني تجميد الكائن الذي يشير إليه.
- معامل بلا محددات: كما هو اليوم.

## `by reference`

```nawa
function calculate(immut x as Int by value, mut y as Int by reference)
    y = x * 2;
end

var total = 0;
calculate(10, ref total);
```

- التنفيذ: المتغير يصبح box مشتركًا (نفس ما يحدث لمتغير تغيّره function value)، فالتعديل يظهر فورًا ويبقى حتى لو خرجت الدالة بـ exception.
- ‏`ref` **contextual**: ‏`var ref = 1;` يعمل.
- ‏`ref` تقبل متغيرًا محليًا معرَّفًا بقيمة (`var x = ...` أو `let`/`mut` بقيمة فورية أو معاملًا). لا fields ولا عناصر مصفوفة ولا `const` ولا قيم مؤقتة.
- ‏`let` و `immut` تُمرَّر فقط إلى `immut ... by reference`.
- النوع يجب أن يطابق تمامًا: لا `Int` إلى `Any` ولا إلى `Int?`.
- ممنوع: نفس المتغير مرتين في نداء واحد، و function value أو `defer` تستعمل معاملًا `by reference`، وتمريره إلى `spawn`، وأخذ الدالة كقيمة.
- في الإصدار الأول: الدوال خارج الـ class فقط، بلا `of`، وبلا default. ‏named arguments تعمل: `swap(b = ref x, a = ref y)`.
- ‏`by reference` لا يفحصه الـ borrow checker بعد.

## `params`

يعمل الآن في دوال الـ class، والـ static، والـ constructors، والـ interfaces، والـ generic classes، ومع default قبله:

```nawa fragment
function tagged(tag as String = "t", params n as Array of Int) as String
```

الموضعية تملأ الثابتة أولًا ثم `params`. التمرير بالاسم (`parts = some`) يعطي المصفوفة كما هي. عند النداء عبر function value لا يوجد `params`: تُمرَّر مصفوفة.
