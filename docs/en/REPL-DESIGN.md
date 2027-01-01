# REPL design

[English](REPL-DESIGN.md) | [العربية](../ar/REPL-DESIGN.md)

**Status: implemented** in the NAWA front end (`nawa` or `nawa repl`); `nawa --legacy-front` gives the
Rust one.

## Requirement

One lasting session that keeps values, **without running earlier inputs again**.

## Chosen design

The running session lives in `nawa`; `nawa-front` translates all accepted sources again with every
input. **Translation repeats, execution does not.**

| Option | Idea | Verdict |
| --- | --- | --- |
| A (chosen) | session in `nawa`, recompile accepted sources each input | reuses the VM session; time grows with the session |
| B | a long-running `nawa-front` compiling only the new input | faster, needs incremental checking with rollback |
| C | a REPL written in NAWA | needs `eval`, which does not exist |

Option B is considered only if the 100th input takes more than 150 ms. Compiling a one-line program
with the whole library took 60 to 80 ms on the development machine; growth with long sessions has not
been measured.

## How it works

1. `nawa` makes a private temporary folder.
2. Each input is written as its own file (its own line numbers).
3. `nawa-front session <lib> <folder> <out>` imports the library, decides whether the input is an
   expression (its value is shown) or a statement.
4. It writes a [module](NIR-MODULE.md) with `mark` lines for where each statement starts.
5. `nawa` reads and **checks** it, then resumes the session.

**Stable names.** A function value held in a variable is bound by name in the next translation, so
lambda names are built from the input file, the enclosing function and the position within it. If a
name a live value uses no longer exists, the input is refused instead of bound wrongly.

Imported files were to be read once because reading them again with every input could change code under
live values.

## Behaviour

| Case | Behaviour |
| --- | --- |
| A variable, function or class with an existing name | error |
| Calling a function not yet defined | error; define both in one input |
| `import` of your own file | its text is kept at first import; edits show after `:reset` |
| Compile error | the whole input is refused, nothing changes |
| Runtime error | what happened before it remains; owned buffers made by the failed input are released |
| A variable whose first value failed | stays declared without a value |
| `nawa-front` fails | the input is refused, the session stays |
| `Env.exit` | ends `nawa` |

`:reset` clears inputs, heap, statics and imported texts; `:quit` ends and removes the temporary
folder (it can remain if the process is killed).

**Redefinition.** Redefining a name is not part of this design: it changes what older values mean and needs a
decision of its own. A variable whose first value failed cannot be declared again without `:reset`. Allowing
a name that **never got a value** to be redefined was proposed for later, in both front ends together.

## The greatest technical risk: stable function names

The module writer named lambdas `function value at line N|k` with one counter `k` for the whole program, so
adding a definition could renumber older ones and **make a variable silently call different code**. The name
is therefore built from the input file, the enclosing function and the order of the lambda in it; copies of
generics are numbered from their types. Before an input runs, `nawa` compares the function signatures,
class fields and closure data of everything a live value uses, and refuses the input if any changed.

## Memory

- Values live in the VM heap and are collected by the GC.
- The texts of inputs accumulate; about 3900 inputs fit in a session.
- The memory of `nawa-front` is released after every input.

## Tasks at the end of an input

- Every input waits for **all its tasks**, as the end of a program does. No task runs on into the next input.
- A task waiting for what cannot happen is a `deadlock` error and is cancelled.
- What it did before remains, including values it put in a channel: a later input can receive them.
- An error inside a task is reported as the input's error.
- Both front ends behave this way.

## Acceptance tests

1. The same session scenarios give **identical output** in both front ends, including the tests of
   `src/repl.rs`.
2. A side effect (printing, writing a file) happens once even after 50 inputs.
3. Function values from a function, a method, a lambda and a generic copy stay right after new definitions.
4. Every case in the behaviour table has a test.
5. `:reset`, then defining the same names with other types.
6. The time of inputs 1, 10, 100 and 500 is measured.

The tests are in `tests/front.rs` (the scenarios of `tests/repl/` run on both front ends and are compared)
and in `src/vm.rs` (refusing what would change a live value).

## How it was built

- **Stable names** and **checking before binding**, as above.
- **Static initialisation:** what already ran is skipped by name, so it does not repeat.
- **Module version 4** (`mark` lines) records where each statement and each static initialiser starts.
- **Temporary files:** a private folder for each translation, deleted after it; nothing remains even with
  `Env.exit`.

## Measurement

Linux, two cores, a session with a function definition in every fifth input:

| Input number | 1 | 10 | 100 | 250 | 500 |
| --- | --- | --- | --- | --- | --- |
| Time (ms) | 55 | 35 | 50 | 60 | 73 |

All are under the 150 ms limit, so incremental compilation (option B) is not needed now.

## Known limits

- `defer` at the top level is not supported in either REPL. The Rust front end gives `internal error` (an old
  fault in it); the NAWA one gives `not yet: this statement`.
- The `cannot load module` message of the NAWA front end does not include the operating system's text.
- Redefining an existing name needs `:reset`.
