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
| `ReadOnlyArray of T` | `length`, `get(i)` or `[i]`, `contains(x)`, `items()`, `copy()` |
| `ReadOnlyMap of (K, V)` | `length`, `has(k)`, `get(k)` or `[k]` (a `V?`), `keys()`, `copy()` |
| `ReadOnlySet of T` | `length`, `contains(x)`, `items()`, `copy()` |

## `for` and `[]`

```nawa
import Nawa.IO;
import Nawa.Set;
import Nawa.ReadOnly;

function main() as Void
    var ports = new Set of Int();
    ports.add(22);
    ports.add(80);
    for port in ports do
        echo! port;
    end

    var view = new ReadOnlyArray of Int([10, 20]);
    for item in view do
        echo! item + view[0];
    end

    var stock = new ReadOnlyMap of (String, Int)(["router": 3]);
    echo! stock["router"] ?? 0;
end
```

```text
22
80
20
30
3
```

- `for x in` goes over a `Set`, a `ReadOnlySet` or a `ReadOnlyArray`. It means `for x in value.items()`: the
  loop walks a new array holding the items as they were when it began, so changing the set inside the loop does
  not change what is visited. That array is a copy and costs one pass over the items.
- `view[i]` of a `ReadOnlyArray` and `view[key]` of a `ReadOnlyMap` mean `view.get(...)`. Writing to them is
  refused: `a read-only view cannot be changed`.
- These rules belong to the library's classes. A program's own class of the same name gets none of them, and
  this is not a general iteration or indexing protocol.

## What is promised, and what is not

- **No copy** is made when a view is made: it looks at the same collection. Whoever holds that collection can
  still change it, and the view shows the change. This is not a frozen value.
- **No way back.** A view is not an `Array`: it cannot be changed, given where an `Array` is
  expected, or taken apart through `Any`.
- **Shallow.** An object or array inside a view is handed out as it is; its own methods still change it.
- **Not** deep immutability and not thread safety. `let`, `immut` and `const` mean what they meant.
- `keys()` and `items()` give new arrays each time.

To protect something from later changes, give out `copy()`, or make a view of a copy.

## Design

The three types are ordinary generic classes of the library with a private field. Nothing was added to the type
system, the compiler, the runtime or NIR (still version 5), and the borrow checker of owned buffers is not
involved. `[]` and `for ... in` are rewritten by the front end written in Nawa into the calls above; the legacy
front end in Rust does not have them. An `Array` is not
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
