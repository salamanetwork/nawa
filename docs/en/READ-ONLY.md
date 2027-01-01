# Read-only views

[English](READ-ONLY.md) | [العربية](../ar/READ-ONLY.md)

`import Nawa.ReadOnly;` gives `ReadOnlyArray of T`, `ReadOnlyMap of (K, V)` and `ReadOnlySet of T`: a
collection that can be read and not changed through this reference.

```nawa
import Nawa.IO;
import Nawa.ReadOnly;

function main() as Void
    var numbers = [1, 2, 3];
    var view = new ReadOnlyArray of Int(numbers);
    numbers.add(4);                 // the owner still can
    echo! view.length;
    var mine = view.copy();         // a collection of its own
    mine.add(5);
    echo! "${view.length} ${mine.length}";
end
```

```text
4
4 5
```

| View | Reading operations |
| --- | --- |
| `ReadOnlyArray of T` | `length`, `get(i)`, `contains(x)`, `copy()` |
| `ReadOnlyMap of (K, V)` | `length`, `has(k)`, `get(k)` (a `V?`), `keys()`, `copy()` |
| `ReadOnlySet of T` | `length`, `contains(x)`, `items()`, `copy()` |

## What is promised, and what is not

- **No copy** is made when a view is made: it looks at the same collection. Whoever holds that collection can
  still change it, and the view shows the change. This is not a frozen value.
- **No way back.** A view is not an `Array`: it cannot be indexed with `[]`, changed, given where an `Array` is
  expected, or taken apart through `Any`.
- **Shallow.** An object or array inside a view is handed out as it is; its own methods still change it.
- **Not** deep immutability and not thread safety. `let`, `immut` and `const` mean what they meant.
- `keys()` and `items()` give new arrays each time.

To protect something from later changes, give out `copy()`, or make a view of a copy.

## Design

The three types are ordinary generic classes of the library with a private field. Nothing was added to the type
system, the compiler, the runtime or NIR (still version 5), and the borrow checker of owned buffers is not
involved. The price is that a view has no `[]` and no `for ... in`: use `get` with an index. An `Array` is not
turned into a view by itself; write `new ReadOnlyArray of T(items)`.

## Cost, measured

An array of 1,000 numbers, best of 7, Linux, 2 processors.

| 20,000 calls of a getter | VM | Built |
| --- | ---: | ---: |
| returns `data.copy()` | 3.02 s | 0.206 s |
| returns a view | 0.034 s | 0.002 s |
| returns the array itself | 0.028 s | 0.001 s |

| 3,000,000 reads | VM | Built |
| --- | ---: | ---: |
| `view.get(i)` | 0.92 s | 0.018 s |
| `array[i]` | 0.52 s | 0.018 s |

A view is one small object. In built programs reading through it costs nothing that could be measured; on the
VM it is one more method call.
