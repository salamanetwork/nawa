# NAWA behaviour

[English](SEMANTICS.md) | [العربية](../ar/SEMANTICS.md)

Status: **binding reference.** The VM and `nawa build` must give the same result for every item here.
Every example is run by `cargo test`.

## 1. Order of evaluation

Expressions are evaluated from left to right. In `a[i] = v`, `a` and `i` come first, then `v`. Named
arguments are also evaluated **in the order written**, then default values in the order declared.

```nawa
import Nawa.IO;

function say(n as Int) as Int
    echo! n;
    return n;
end

function two(a as Int, b as Int) as Void
end

function main(args as Array of String) as Void
    two(say(1), say(2));
    two(b = say(4), a = say(3));
    var list = [0];
    list[say(0)] = say(5);
end
```

```text
1
2
4
3
0
5
```

## 2. Integers

Overflow is an error, not a wrap-around. Division by zero is an error.

```nawa
function main(args as Array of String) as Void
    var big = 9223372036854775807;
    big += 1;
end
```

```error
integer overflow
```

```nawa
function main(args as Array of String) as Void
    var zero = 0;
    var x = 1 / zero;
end
```

```error
division by zero
```

## 3. Float and Decimal

`Float` follows IEEE 754, so dividing by zero is not an error. With `Decimal` it is.

## 4. Printing Float

A whole number always shows `.0`; very large and very small numbers use `e`.

```nawa
import Nawa.IO;

function main(args as Array of String) as Void
    var zero = 0.0;
    echo! 2.0;
    echo! 0.1 + 0.2;
    echo! 1.0 / zero;
    echo! -1.0 / zero;
    echo! zero / zero;
    echo! 100000000000000000000.0 * 10.0;
    echo! 0.0000001;
end
```

```text
2.0
0.30000000000000004
inf
-inf
NaN
1e21
1e-7
```

## 5. Order of Map and Set

Insertion order. Changing the value of an existing key keeps its place; removing and adding again
moves it to the end.

```nawa
import Nawa.IO;

function main(args as Array of String) as Void
    var m = ["a": 1, "b": 2, "c": 3];
    m.remove("a");
    m["a"] = 9;
    m["b"] = 5;
    echo! m.keys().join(",");

    var s = new Set of String();
    s.add("x");
    s.add("y");
    s.remove("x");
    s.add("x");
    echo! s.items().join(",");
end
```

```text
b,c,a
y,x
```

## 6. Contracts

`requires` is checked before the function, `ensures` after it returns normally (not when it throws).
`invariant` is checked after construction and after every call from outside, even when that call
leaves with an error. A call from inside the object is not checked.

```nawa
import Nawa.IO;

class Counter
    invariant self.n >= 0

    private
        var n as Int = 0;
    end

    public
        function dip() as Void
            self.n = -1;
            self.n = 0;
        end

        function inside() as Void
            self.breakIt();
            self.n = 0;
        end

        function breakIt() as Void
            self.n = -1;
        end
    end
end

function main(args as Array of String) as Void
    var c = new Counter();
    c.dip();
    c.inside();
    echo! "fine";
    c.breakIt();
end
```

```error
invariant
```

## 7. Strings

Length and indexing count Unicode scalar values, not bytes. `length` and `s[i]` take constant time
(the first access to a non-ASCII string builds an index once). Strings never change.

```nawa
import Nawa.IO;

function main(args as Array of String) as Void
    var s = "a😀ن";
    echo! s.length;
    echo! s[2];
    echo! s[1..2];
end
```

```text
3
ن
😀ن
```

## 8. Runtime errors

Overflow, out-of-bounds, out-of-range values and broken contracts **stop the program**; `catch` does
not catch them. `catch` catches only what `throw` threw.

```nawa
import Nawa.IO;

function main(args as Array of String) as Void
    var a = [1];
    try
        var x = a[5];
    catch e as Error
        echo! "caught";
    end
end
```

```error
out of range
```
