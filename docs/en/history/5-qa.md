# If someone asks: questions, answers and a glossary

> **Archived:** a historical record that is not updated and may describe old behaviour. Current documents are in the [index](../INDEX.md). English counterpart of [the Arabic original](../../ar/5-qa.md).

## The 30-second answer

> NAWA is a statically typed, object-oriented language focused on Programming by Contract.
> It runs interpreted on a VM, or compiled to native code through LLVM.
> Its compiler is written twice: in Rust, and in NAWA itself, which can build itself.

## Expected questions

**What sets it apart?** Contracts are part of the language (`requires`, `ensures`, `invariant`), null safety, and operations that stop with an error instead of giving a wrong result (overflow, for example).

**Interpreter or compiler?** Both, from the same NIR.

**How does it use LLVM?** It writes LLVM IR as text and `clang` converts it. The LLVM library is not linked.

**What is NIR?** The intermediate representation of the project: the last form carrying NAWA's meaning before the VM or LLVM.

**How is memory cleaned?** A mark-and-sweep garbage collector, with live pointers known from a shadow stack. There are also `defer` and `Memory.collect()`.

**Are there threads?** Green threads with `spawn` and channels, on one core, in the same order every run.

**What is self-hosting?** The compiler is written in the language it compiles.

**How do you know the compiler written in NAWA is right?** It is compared with the Rust compiler, and made to build itself twice with identical output.

**Which built which first?** The Rust compiler is stage 0. It builds the NAWA compiler, which builds itself.

**Is it ready for production?** Not yet. A learning and personal project, with no external libraries and no long real use.

## Glossary

| Term | Meaning |
|---|---|
| token | the smallest word of code: a name, a number, a symbol |
| lexer | splits characters into tokens |
| parser | arranges tokens into a tree |
| AST | that tree (Abstract Syntax Tree) |
| macro | code that generates code at compile time |
| desugar | turning shortcuts into their basic form |
| type checker | the part that checks types |
| lowering | going from a higher form to a simpler one |
| IR | a representation between the language and the machine |
| basic block | statements in a row with no jump into the middle |
| register | a slot for a temporary value |
| back end | the part that produces the output (bytecode or LLVM) |
| bytecode | instructions for the VM |
| runtime | helper code inside every program |
| GC | automatic memory cleaning |
| monomorphization | a copy of a generic function for each type |
| bootstrapping | a language building its own compiler |
| fixed point | a compiler that builds itself produces the same output |
| CI | tests run automatically on GitHub at every push |
