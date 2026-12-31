# Licensing

[English](LICENSING.md) | [العربية](../ar/LICENSING.md)

NAWA is licensed `MIT OR Apache-2.0` ([MIT](../../LICENSE-MIT), [Apache-2.0](../../LICENSE-APACHE)):
you choose either one. `Copyright (c) 2026 Ahmed Salama` covers the founder's original material;
other contributors keep the copyright of their own work. This page describes the project; it is not
legal advice.

## Your programs

Using the compiler does not put NAWA's license on your source code. Applications may be commercial,
proprietary, educational or open source, under the license you choose.

A **compiled** program also contains code that is not yours, and that code keeps its license:

| Part | License | Inside your compiled program |
| --- | --- | --- |
| Compiler (`selfhost/`, `src/`, `nawa`, `nawa-front`) | MIT OR Apache-2.0 | no |
| Runtime (`runtime/` and the files of `src/` it shares) | MIT OR Apache-2.0 | yes, linked in |
| Standard library (`lib/Nawa`) | MIT OR Apache-2.0 | yes, the parts you use |
| Rust standard library, linked into the runtime | MIT OR Apache-2.0, of the Rust project | yes |
| C libraries of your system, and libraries you link with `--link` | their own | depends on how you link |
| Code generated from your source | yours, apart from the parts above | — |

NAWA uses no external Rust crates.

So when you **distribute** a compiled program, the conditions of the licenses of the embedded parts
apply. Your own code is not affected. No runtime exception exists today.

## The notice file

Each distribution package carries `THIRD-PARTY-NOTICES.txt`. You may ship that file with your program:
it holds NAWA's license texts and the notices of the Rust components linked into the runtime. If you
build NAWA from source, make it for your own build:

```text
cargo build --release
python3 tools/notices.py THIRD-PARTY-NOTICES.txt
```

The list of components is read from the runtime library that was built, and the notices from the
documentation of the Rust toolchain. The package also carries that toolchain's page,
`rust-COPYRIGHT-library.html`.

Limits of this file:

- The toolchain has no notice for some linked versions (`addr2line`, `memchr`, `miniz_oxide` with Rust
  1.100.1), and the library does not record the version of others. The file then gives the notice of
  the nearest or newest listed version **and says so**.
- It does not cover libraries you link yourself (`--link`) or the C libraries of your system.
- On Linux, programs load the system's C library when they run. Nothing of it is in the packages.
- On Windows, `nawa.exe` and `nawa-front.exe` contain Microsoft's C runtime, under Microsoft's terms
  for redistributing it. A program built by `nawa build` does not contain it: it needs the Visual C++
  runtime on the machine where it runs.

## Fonts

The Arabic book is set in Noto Naskh Arabic, kept unmodified in [`docs/ar/fonts/`](../ar/fonts/README.md)
under the SIL Open Font License 1.1 with its [license text](../ar/fonts/OFL.txt). The fonts are not part of
the compiler or of anything it builds.

## Contributions

A contribution intentionally submitted for inclusion is offered under `MIT OR Apache-2.0`, and is
certified with the [Developer Certificate of Origin 1.1](https://developercertificate.org/). See
[Contributing](../../CONTRIBUTING.md). There is no Contributor License Agreement and no copyright
assignment. Earlier contributions are not relicensed by this policy.

## Open items

- A [runtime linking exception](RUNTIME-EXCEPTION-RFC.md) is described, and is **not** adopted.
