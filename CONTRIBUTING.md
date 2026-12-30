# Contributing to NAWA

[English](CONTRIBUTING.md) | [العربية](CONTRIBUTING.ar.md)

## Before you start

Read [Getting started](docs/en/GETTING-STARTED.md) and [Architecture](docs/en/ARCHITECTURE.md). The project is licensed `MIT OR Apache-2.0` ([MIT](LICENSE-MIT), [Apache-2.0](LICENSE-APACHE)). Contribute only code you have the right to give under these licenses.

## License of contributions

A contribution you intentionally submit for inclusion is licensed `MIT OR Apache-2.0`, with no other
conditions. You keep your copyright; there is no Contributor License Agreement and no assignment.

Certify each commit with the [Developer Certificate of Origin 1.1](https://developercertificate.org/):
`git commit -s` adds the `Signed-off-by` line with your name and email. Add it only for yourself. See
[Licensing](docs/en/LICENSING.md).

## Layout

| Folder | Contents |
| --- | --- |
| `selfhost/` | the compiler written in NAWA (the reference front end) |
| `src/` | the VM, module reader, REPL, legacy front end |
| `runtime/` | the runtime of native programs |
| `lib/Nawa/` | the shipped library |
| `tests/`, `bench/`, `examples/`, `tools/` | tests, benchmarks, examples, scripts |
| `docs/en/`, `docs/ar/` | documentation |

## Build and test

```sh
cargo build --release
target/release/nawa --legacy-front build selfhost/module.nw -o target/release/nawa-front
cargo test --release
python3 tools/check_docs.py target/release/nawa
```

See [Testing](docs/en/TESTING.md).

## Rules

- **No external Rust crates.**
- Windows and Linux both work, and the bootstrap stays reproducible.
- The VM and native programs behave the same.
- No undocumented breaking change: old programs keep working.
- Do not weaken or delete a test to make a change pass.
- Avoid unnecessary coupling; keep the language simple.

## Changing the compiler

- New language features go into `selfhost/` only. That code is compiled by the legacy front end, so it
  uses only what Stage 0 accepts.
- A feature touching run time must work on the VM (`src/`) and native (`selfhost/Llvm.nw`,
  `runtime/`).
- A change to the module format raises its version ([NIR module](docs/en/NIR-MODULE.md)).
- Rebuild `nawa-front` after changing `selfhost/`.
- Performance claims need measurements ([Testing](docs/en/TESTING.md#benchmarks)).

## Adding a feature

1. Larger changes start as a proposal ([template](docs/en/RFC-INDEX.md)). Syntax, safety guarantees,
   the memory model and dependencies need the owner's decision.
2. Implement it with positive, negative and regression tests.
3. Update the documentation **in English and Arabic**, and the changelog.

## Conventions

- Source comments in clear, simple English. Existing Arabic text is not removed.
- Commit messages, release notes and contributor documents in English; one topic per commit; say what
  changed and why.
- Do not run `cargo fmt` over the project: the code is formatted by hand.

## Pull requests and reports

Open a pull request against `main`; CI must pass on both systems. Report bugs with the smallest
program that shows the problem, the output, `nawa --version` and your system. For security problems
see [SECURITY.md](SECURITY.md).
