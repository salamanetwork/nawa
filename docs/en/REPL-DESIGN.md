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
folder (it can remain if the process is killed). About 3900 inputs per session.
