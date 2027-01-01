# Private declarations

[English](VISIBILITY.md) | [العربية](../ar/VISIBILITY.md)

`private` before a declaration at the top of a file makes its name known in that file only.

```nawa fragment
private const LIMIT = 100;

private function clamp(n as Int) as Int
    if n > LIMIT then
        return LIMIT;
    end
    return n;
end

function safe(n as Int) as Int
    return clamp(n);
end
```

Another file that imports this one can call `safe`. Naming `clamp` or `LIMIT` there is a compile error:
`'clamp' is private to module 'shapes'`. Declarations without the word are public, as before; old programs
keep their meaning.

## What can be private

Functions, classes, interfaces, records, structs, native records, enums, constants and `type` names.

Not `main`, not tests or macros, not `extend` blocks or functions, and not `external` functions (their name is a
symbol of a C library; call one from a private function). An exported function cannot be private. There is no
package or `internal` level. Members of a class keep their own `public`, `private` and `protected`.

## The boundary is the file

A module is the dotted name of an `import`, looked up beside the main file; each is loaded once. Private names
cannot be reached by a plain import, through `as`, by writing the module's name before them, by inheriting or
implementing, as a type argument, or in `is`. Two files may each have their own private `Helper`, and a public
`help` elsewhere is a different thing from a private `help`. The tests in a file use its private declarations;
tests in other files follow the rules of everyone else.

In an imported file a private declaration is called `module.Name`, as declarations of a module imported with
`as` are, and that is what printing a private record shows.

## Modules of the standard library

The rules are the same in the modules read with `import Nawa.X;`. Their private names are theirs: a program
that declares the same name gets its own declaration, and the module keeps calling its own. Their constants,
`type` names, enums, interfaces and static fields are part of the module like its functions and classes. A
library module has no `as` name, and `Nawa.X.Name` is not a way to write a public name of it.

The legacy front end reads the library built into it and refuses `private` there too. A module that it must
read, which includes every module the compiler itself imports, cannot use `private` yet.

## What is offered may not mention what is private

A public declaration may not name a private type of its file: not in parameters or results, public or protected
fields and methods, properties, constructors, the parent class or interfaces, enum cases, `type` names, bounds,
or the errors listed after `throws`, however deep inside `Array`, `Map`, `?` or a function type. The message is
`public function 'f' exposes the private type 'H'`. In a file that declares private types, the parameters of
public functions need their types written.

A private class may implement a public interface or inherit a public class, and be given out as that.

## Limits

- This is about **names**. It is not a security boundary. An object of a private class may still be held as
  `Any` or through a public interface, and a thrown private error is still caught as `Error`.
- A constructor cannot be kept to its module: see the [proposal](CONSTRUCTOR-VISIBILITY-RFC.md).
- A public macro may use the private names of its own file; what it expands to is what its author offers.
- Checked by the front end written in NAWA. The legacy front end refuses the word `private` at the top of a
  file, and a REPL input cannot declare something private (files it imports can).
- NIR and the module format are unchanged (version 5).
