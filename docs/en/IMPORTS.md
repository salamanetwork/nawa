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

When a file takes single things from a module, and does not also import the whole module, the
other names of that module cannot be used in that file. This holds for your own modules and for
standard modules. A standard module that no file imports whole also shows nothing but the things
that are taken from it, and a module that is only read because another module needs it shows
nothing at all: add `import Nawa.Time;` to use `Time`.

A REPL session is the exception: it may use the whole standard library (but `FFI`) without asking.
`String`, `Console` and the other names of the modules that are always there need no import.

In a session a name given with `as` (a module's or a single thing's) stays for the inputs that
follow. It ends when an input gives the name to something else, declares it (`var`, a function, a
type), or at `:reset`. An input that does not compile leaves nothing behind. An input that compiles
and then fails while running keeps its names, as it keeps what it already did.

## Passing on: `public import`

A module passes a thing on to who imports it with `public import`:

```text
// shop/Api.nw
public import total from shop.Order;
public import { Rate as Vat } from shop.Order;
public import sqrt from Nawa.Math;
```

- It names single things, not a whole module (whole modules are shared already, see below).
- The file that writes it can use the things too.
- `import { total, Vat } from shop.Api;` and `import shop.Api;` both reach them, and so does a
  front that passes them on again. A circle of `public import` is an error.
- `import shop.Api as api;` gives `api.total`. A static of a standard class (such as `sqrt`) is
  not reached through the alias: import it by name.
- A plain `import` is never passed on.

## Not yet

Names of a module imported without `as` are shared with the whole program, as before. The old front end
(`--legacy-front`), also in its REPL, reads only the older forms and hides nothing in a REPL session.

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
