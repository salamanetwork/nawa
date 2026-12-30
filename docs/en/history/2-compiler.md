# Inside the compiler: how it works

> **Archived:** a historical record that is not updated and may describe old behaviour. Current documents are in the [index](../INDEX.md). English counterpart of [the Arabic original](../../ar/2-compiler.md).

## The big picture

The compiler is a **pipeline**: each stage takes one form of the program and produces a form closer to the machine.

```mermaid
flowchart TD
    S[".nw file"] --> L["Loader: gathers the files and the library"]
    L --> X["Lexer: characters to tokens"]
    X --> P["Parser: tokens to an AST"]
    P --> M["Expand: unfolds macros"]
    M --> G["Generics and Desugar: simplify"]
    G --> C["Checker: checks types"]
    C --> N["Lowering: to NIR"]
    N --> B["bytecode"]
    N --> I["LLVM IR (text)"]
    B --> V["VM: nawa file.nw"]
    I --> K["clang + runtime"]
    K --> E["native program"]
```

**The key idea:** everything before NIR is shared. After NIR there are two roads: immediate execution on the VM, or a native program. Both must give **the same result**.

## One example through the whole pipeline

```
import Nawa.IO;

function add(a as Int, b as Int) as Int
    return a + b;
end

function main() as Void
    echo! add(2, 3);
end
```

### 1) Lexer: `nawa tokens add.nw`

The characters are split into words, each with its position (line:column):

```
1:1 Keyword import
1:8 Ident Nawa
1:12 Dot
1:13 Ident IO
1:15 Semicolon
3:1 Keyword function
3:10 Ident add
```

### 2) Parser: `nawa tree add.nw`

The tokens become a tree (AST). Note that `a + b` became `(Add (name a) (name b))`:

```
(3 function add ... (type Int) [] [(4 return (Add (name a) (name b)))] ...)
(7 function main ... [(8 macro echo! (call (name add) (int 2) (int 3)))] ...)
```

### 3) Checker

It makes sure every type is right **before running**. For `var n as Int = "five";`:

```
e.nw:3:5: error: n: expected Int, found String
  |
3 |     var n as Int = "five";
  |     ~~~~~~~~~~~~~~~~~~~~~~
```

It also records notes for the next stage (such as "this value must be checked to be in the range of `Byte`").

### 4) NIR: `nawa ir add.nw`

This is **the heart of the compiler**: a simple form in which every value has a type and nothing is implicit.

```
fn add(%0: i64, %1: i64) -> i64
  locals $a: i64, $b: i64
b0:
  store $a, %0
  store $b, %1
  %2 = load $a
  %3 = load $b
  %4 = add.i64 %2, %3
  ret %4

fn main() -> void
b0:
  %0 = const.i64 2
  %1 = const.i64 3
  %2 = call add(%0, %1)
  native Console.writeLine(%2)
  ret
```

`%2` is a register, `$a` a local variable, `b0` a basic block.

**Contracts** are ordinary instructions here. A function `half` with `requires n % 2 == 0` and `ensures result * 2 == n` gives:

```
  %5 = eq.i64 %3, %4
  require %5
  ...
  %13 = eq.i64 %11, %12
  ensure %13
  ret %14
```

### 5) LLVM IR: `nawa build add.nw --emit-llvm`

The same `a + b` became:

```
%t1 = call {i64, i1} @llvm.sadd.with.overflow.i64(i64 %r2, i64 %r3)
%t2 = extractvalue {i64, i1} %t1, 1
br i1 %t2, label %bad3, label %good3
bad3:
  store i64 4, ptr @nawa_at
  call void @nawa_rt_fail(ptr @s1, i64 16, i64 4)
```

So overflow is **an error with its line number**, not a silently wrong result. The VM behaves the same.

### 6) clang

It takes the `.ll` file and the runtime and produces the program. The LLVM library is not linked: the compiler only writes **text**.

## The runtime: what goes into every program

| File | Job |
|---|---|
| `runtime/lib.rs` | strings, collections, printing, errors and files |
| `runtime/heap.rs` | memory and the garbage collector |
| `runtime/green.rs` and `context.rs` | green threads and stack switching |

**The GC** is mark-and-sweep. Every function records the pointers it holds in a **shadow stack**. When allocation passes a limit, the GC marks everything still reachable and frees the rest.

**Run-time error messages** show the source line and the chain of calls:

```
r.nw:3:5: error: index 5 is out of range (length 1)
  |
3 |     return a[5];
  |     ~~~~~~~~~~~~
  at get (r.nw:3)
  at main (r.nw:6)
```

## Bootstrapping: the compiler written in NAWA

**Bootstrapping** means the language writes its own compiler. There are two compilers with the same pipeline:

```mermaid
flowchart TD
    R["The compiler written in Rust"] -->|"builds selfhost/build.nw"| A["The first compiler"]
    A -->|"compiles NAWA's own code"| B["second.ll, then the second compiler"]
    B -->|"compiles NAWA's own code"| C["third.ll"]
    C --> D{"second.ll = third.ll ?"}
    D -->|"yes, byte for byte"| OK["The compiler is stable on itself"]
```

If the compiler had a mistake that changes its output when it builds itself, the two files would differ. This test runs in CI on Windows and Linux.

### What was in NAWA and what was still in Rust

| Part | In NAWA | In Rust |
|---|---|---|
| From the lexer to LLVM IR | ✅ | ✅ |
| The runtime and the GC | ❌ | ✅ |
| The VM, the REPL and `nawa test` | ❌ | ✅ |
| Turning LLVM IR into a program | `clang` | `clang` |

### `nawac` behind the scenes

```mermaid
flowchart TD
    Z["nawa setup (once)"] --> H["~/.nawa: library, runtime and clang settings"]
    F["nawac program.nw"] --> T["a temporary folder beside the output"]
    H --> T
    T --> IR["program.ll"]
    IR --> CL["clang"]
    CL --> OUT["the program; the temporary folder is removed"]
```

## Map of the files: to read the code

Read in this order. Each Rust file in `src/` has a counterpart in `selfhost/`, with comments in simple English.

| Stage | Rust | NAWA |
|---|---|---|
| loading files | `loader.rs` | `Loader.nw` |
| tokens | `lexer.rs`, `token.rs` | `Lexer.nw`, `Token.nw` |
| the tree | `parser.rs`, `ast.rs` | `Parser.nw`, `Ast.nw` |
| macros | `expand.rs` | `Expand.nw` |
| simplification | `desugar.rs`, `generics.rs`, `namespaces.rs` | `Desugar.nw`, `Generics.nw`, `Namespaces.nw` |
| type checking | `checker.rs` | `Checker.nw`, `Body.nw`, `Rules.nw`, `Ty.nw`, `Flow.nw` |
| after checking | `templates.rs` | `Prepare.nw` |
| NIR | `nir/lower.rs`, `nir/mod.rs` | `Lower.nw`, `Nir.nw` |
| LLVM | `llvm/mod.rs` | `Llvm.nw` |
| error messages | `diagnostics.rs` | `Report.nw` |
| execution | `vm.rs`, `nir/bytegen.rs` | none |

## What a new feature touches

1. The lexer and the parser (for new syntax).
2. The checker (rules and error messages).
3. NIR lowering, with both back ends (bytecode and LLVM).
4. **The same** in `selfhost/`, or the two compilers differ.
5. An example in the guide and a line in `tests/all_features`.

That was the price of two compilers: every feature was written twice. In return, comparing them catches mistakes.
(Today new features go into `selfhost/` only.)

## How the work was verified

| Test | Compares |
|---|---|
| about 180 tests | language rules, error messages and the guide's examples |
| `tests/all_features` | one program with every feature; its output must match the expected file |
| `tests/selfhost.rs` | the compiler in NAWA against the one in Rust, and bootstrapping |
| `NAWA_CHECK_BUILD=1` | the native program against the VM |
| CI | all of this on Windows and Linux |
