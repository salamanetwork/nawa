# RFC: operators of a program's own types

[English](OPERATORS-RFC.md) | [العربية](../ar/OPERATORS-RFC.md)

Status: approved by the assignment of January 2027 (milestone M7) and implemented in the front end
written in NAWA.

## Form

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

A class writes them in a `public` part; a record writes them beside its functions. `operator` is a
word only there.

| written | runs | gives |
| --- | --- | --- |
| `a + b`, `a - b`, `a * b`, `a / b`, `a % b` | `operator +` `-` `*` `/` `%` of the class of `a` | what it declares |
| `-a` | `operator -()` | what it declares |
| `a < b`, `<=`, `>`, `>=` | `operator compare` of the class of `a` | `Bool`, from the sign of the `Int` |

## Rules

- **The left side decides.** There is no search over both sides and no conversion of either, so there
  is never a choice between two methods. `money * 3` works; `3 * money` does not.
- **One of each in a class.** There is no overloading by the type of the right side.
- **Built-in operators are unchanged,** and so are precedence and the order of evaluation: left, right,
  then the call.
- **An operator is a method:** it may have `requires` and `ensures`, is inherited, and runs the method of
  the object's own class.
- **It cannot throw** and takes no type parameters of its own. The operators of a generic class use the
  class's types.

## Not covered

- `==` and `!=` keep their meaning (a record compares by content), so that maps, sets and `contains`
  agree with them. A type cannot redefine equality.
- `a += b`: write `a = a + b`.
- Indexing, bitwise, shift, `**`, conversions, operators through an interface, in a generic function, or
  added by `extend` (see the study below).

## Compound assignment

`+=`, `-=`, `*=`, `/=` and `%=` use the operator of the class: `a += b` is `a = a + b`. The left side
is read once and written once, and must be a variable or a field; for an element of an array or
a call's result, write it out.

## The remaining proposals, studied

The parser now says which operators there are when another one is declared:
`an operator is one of + - * / % or compare; the others cannot be redefined`.

| Proposal | State | What it needs before it can be built |
| --- | --- | --- |
| `==`, `!=` of a class | Deferred, needs a decision | Maps, sets, `contains` and equality of collections compare inside the runtime. An own `==` has to come with a matching hash, and the runtime would have to call program code for both. Without that, two keys could be equal by `==` and distinct in a `Map`. The assignment lists `==` in the first scope; it is not done |
| Operators on a type parameter | Deferred | A generic body is compiled once for all types. It needs a constraint that names the operator and a way to pass the method along. `Comparable` and `Number` stay limited to the built-in types |
| `a[i]`, `a[i] = v` | Proposed | `get` and `set` of the class, with rules for compound assignment and for ownership. The read-only views have reading `[]` as a special case of the library |
| `&`, `\|`, `^`, `~`, `<<`, `>>` | Not proposed | No workload has asked for them |
| `**` | Not proposed | A named method says more |
| Conversions | Not proposed | Would bring implicit conversion, which the rules above exclude |
| Through an interface | Proposed | The interface would declare operators; follows constraints on operators |
| Added by `extend` | Deferred | Needs the activation rules of extensions to apply to an operator |

## Cost, measured

3,000,000 additions of a two-field record, best of 7, Linux, 2 processors
(`tools/bench_operators.nw`):

| | VM | Built |
| --- | ---: | ---: |
| `a.plus(b)` | 1669 ms | 115-118 ms |
| `a + b` | 1665 ms | 125-126 ms |

On the VM there is no difference. In the built program the operator form took about 8% longer in each of
three runs; the cause has not been looked into.
