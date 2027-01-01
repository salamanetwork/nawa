<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="branding/logo/svg/nawa-logo-dark.svg">
    <img alt="NAWA logo" src="branding/logo/svg/nawa-logo-light.svg" width="140">
  </picture>
</p>

<h1 align="center">NAWA</h1>

<p align="center"><strong>Simplicity Meets Power.</strong></p>

[English](README.md) | [العربية](README.ar.md)

[![CI](https://github.com/salamanetwork/nawa/actions/workflows/ci.yml/badge.svg)](https://github.com/salamanetwork/nawa/actions/workflows/ci.yml)
[![Dist](https://github.com/salamanetwork/nawa/actions/workflows/dist.yml/badge.svg)](https://github.com/salamanetwork/nawa/actions/workflows/dist.yml)

NAWA is a statically typed, general-purpose programming language with **programming by
contract** built in. A program runs on NAWA's own bytecode virtual machine, or is compiled to a
native executable through LLVM. The compiler's front end is written in NAWA itself.

It aims for a readable syntax that stays simple for everyday programs, while ownership, manual memory and C
interoperability are there when a program needs more control.

> **Simple by Design. Safe by Default. Powerful by Choice. Built to Evolve.**

**Status:** version 0.5, under active development. It is not ready for production use. The
language and its libraries can still change.

## Why NAWA

- **Contracts are part of the language:** `requires`, `ensures`, `invariant`, `old` and `result`.
- **One language at several levels:** managed memory by default, owned buffers with borrowing when
  you want deterministic release, and `unsafe` pointers when you need full control.
- **The same program, two ways:** `nawa app.nw` starts immediately; `nawa build app.nw` makes a
  native executable. Both are expected to give the same output and errors.
- **No external Rust crates**, and a compiler that can build itself.

It is meant for command-line tools, automation and network utilities, teaching, and experiments in
language and compiler design. Libraries for web, AI, embedded and similar areas are not written yet.

## What works today

| Area | Status |
| --- | --- |
| Static types, type inference, nullable types `T?`, `Any` with `is` | Implemented |
| Functions, named and default arguments, `params`, function values, closures | Implemented |
| Classes, records, structs, interfaces, abstract classes, properties | Implemented |
| Generics, `enum` with data, `match` patterns | Implemented |
| Contracts, exceptions with declared `throws`, `defer`, `Result of T` | Implemented |
| Tasks and channels (cooperative, on one operating-system thread) | Implemented |
| Macros, modules, test blocks, REPL | Implemented |
| `let`, `auto`, `mut`, `immut` with definite assignment; `by reference` parameters | Implemented |
| Rectangular and nested arrays | Implemented; compact storage in native builds only |
| Garbage-collected memory | Implemented |
| `OwnedBuffer`, `move`, `View`, `MutableView`, `borrow` | Implemented, with [temporary restrictions](docs/en/OWNERSHIP.md) |
| Pointers, slices, manual memory, `unsafe`, C calls and `Nawa.FFI` | Implemented for native builds on x86-64 |
| [Libraries that C calls](docs/en/EXPORTS-RFC.md) (`@export`, object, header, `.so`, DLL) | Experimental, x86-64 Linux and Windows; a fatal error ends the host |
| Self-hosted front end and bootstrap through a NIR module | Implemented |
| Function extensions | Experimental |
| Moves along branches and loops, reassigning an owned buffer | Implemented |
| Reborrowing, package manager, LSP, other architectures | Planned |

## Quick start

You need Git, a Rust toolchain (the compiler builds with stable `cargo`), and **clang** to build the
NAWA front end. CI uses LLVM 23.1.

Linux:

```sh
git clone https://github.com/salamanetwork/nawa.git
cd nawa
cargo build --release
target/release/nawa --legacy-front build selfhost/module.nw -o target/release/nawa-front
export NAWA_LIBRARY="$PWD/lib/Nawa"
target/release/nawa --version
target/release/nawa examples/classes.nw
```

Windows (PowerShell):

```powershell
git clone https://github.com/salamanetwork/nawa.git
cd nawa
cargo build --release
.\target\release\nawa.exe --legacy-front build selfhost\module.nw -o target\release\nawa-front.exe
$env:NAWA_LIBRARY = "$PWD\lib\Nawa"
.\target\release\nawa.exe --version
.\target\release\nawa.exe examples\classes.nw
```

With `nawa` on your path:

```sh
nawa app.nw                 # run
nawa build app.nw -o app    # native executable
nawa test app.nw            # run the test blocks
nawa                        # REPL
nawa --legacy-front app.nw  # the old front end written in Rust (Stage 0)
```

`import shop.Order;` loads `shop/Order.nw` next to your main file. More in
[Getting started](docs/en/GETTING-STARTED.md), including a self-contained distribution.

## A small program

```nawa
import Nawa.IO;

class Account
    invariant self.balance >= 0

    private
        var balance as Int = 0;
    end

    public
        function deposit(value as Int) as Void
            requires value > 0
            ensures self.balance == old(self.balance) + value

            self.balance += value;
        end

        function total() as Int
            return self.balance;
        end
    end
end

function main() as Void
    var account = new Account();
    account.deposit(50);
    echo! "Balance: ${account.total()}";
end
```

```text
Balance: 50
```

## Ecosystem

- **This repository:** the language, the compiler, the VM, the native runtime, and the small
  `Nawa.*` library that ships with them (`lib/Nawa`).
- **NAWA Standard Library, NDL and a package registry:** separate projects, still early and not
  public yet. There is no package manager today.

## Documentation

- [Documentation index](docs/en/INDEX.md)
- [Getting started](docs/en/GETTING-STARTED.md) · [Language guide](docs/en/GUIDE.md) ·
  [Language reference](docs/en/REFERENCE.md) · [Command line](docs/en/CLI.md)
- [Roadmap](docs/en/ROADMAP.md) · [Changelog](CHANGELOG.md)

## Contributing, issues and security

- [Contributing](CONTRIBUTING.md)
- Bugs and ideas: [GitHub issues](https://github.com/salamanetwork/nawa/issues)
- [Security](SECURITY.md)
- Releases are Git tags (`v0.1.0` to `v0.5.0`). `main` is ahead of the latest tag.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option (`MIT OR Apache-2.0`). Copyright (c) 2026 Ahmed Salama.
The repository uses no external crates. A program made by `nawa build` contains the NAWA runtime,
which is covered by the same licenses.
