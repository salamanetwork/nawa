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

So when you **distribute** a compiled program, the conditions of MIT or of Apache-2.0 apply to the
embedded parts: in practice, ship the license text and the copyright notices with your program (for
example in a `THIRD-PARTY-NOTICES` file). Your own code is not affected. No runtime exception exists
today.

## Contributions

A contribution intentionally submitted for inclusion is offered under `MIT OR Apache-2.0`, and is
certified with the [Developer Certificate of Origin 1.1](https://developercertificate.org/). See
[Contributing](../../CONTRIBUTING.md). There is no Contributor License Agreement and no copyright
assignment. Earlier contributions are not relicensed by this policy.

## Open items

- A runtime exception, so that distributing a compiled program needs no notice, is a proposal waiting
  for the owner's decision.
- The distribution packages carry NAWA's license files. A notice for the Rust standard library inside
  the `nawa` binaries and compiled programs is not yet included.
