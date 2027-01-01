# Imports

[English](IMPORTS.md) | [العربية](../ar/IMPORTS.md)

One resolver reads every form of `import`. All forms are read before anything runs, and their
order does not matter.

| Form | Meaning |
| --- | --- |
| `import Nawa.Math;` | a module |
| `import Nawa.*;` | every standard module except `FFI` (not their sub-folders) |
| `import shop.Order as o;` | the module under another name: `o.total` |
| `import total from shop.Order;` | one thing of a module |
| `import total as sum from shop.Order;` | one thing under another name |
| `import { sin, cos } from Nawa.Math;` | several things; a comma may follow the last |
| `import { Math, File } from Nawa;` | several modules of one root |
| `import { Math, IO.{File, Path} } from Root;` | groups inside groups, over several lines |
| `import { Nawa.Math, shop.Order };` | several roots |
| `import Nawa.{IO, Math};` | the same as `{ IO, Math } from Nawa` |

`from` is a word only here. The last name of a path is a module when such a module exists, and
otherwise one thing of the module before it. For a standard module, a static of the class with the
module's name can be taken too (`sqrt` is `Math.sqrt`).

Two imports that give one name to different things are an error, as are a name the module does not
have, a private one, and a name the file also declares itself.

## What is hidden

When a file takes single things from a module of your own, and does not also import the whole
module, the other names of that module cannot be used in that file. Standard modules stay visible
to the whole program, as before: taking single things from them checks the names but hides nothing.

## Not yet

A file cannot re-export what it imports in so many words; names of a module imported without `as`
are shared with the whole program, as before. Both the old front end (`--legacy-front`) and the
REPL's own line parser read only the older forms.

## Example

```nawa
import Nawa.IO;
import Nawa.Math as M;
import { sqrt, abs as absolute } from Nawa.Math;
import File as NativeFile from Nawa.File;
import { Math, File } from Nawa;

function main() as Void
    echo! M.Math.sqrt(4.0);
    echo! sqrt(9.0);
    echo! absolute(-3);
    echo! NativeFile.exists("no such file");
end
```

```text
2.0
3.0
3
false
```
