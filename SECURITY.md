# Security

[English](SECURITY.md) | [العربية](SECURITY.ar.md)

NAWA is experimental and not ready for production. No version receives guaranteed security fixes;
fixes go to `main`.

## What is not protected

- **There is no sandbox.** A NAWA program, a NIR module and a native program have the rights of the
  user who runs them.
- `unsafe` and `external function` can corrupt memory; nothing inside them is guaranteed.
- A checked module is well-formed, not safe to run from an untrusted source
  ([NIR module](docs/en/NIR-MODULE.md#security)).

## What counts as a security problem

- Memory unsafety from safe code.
- **Ownership defects:** a buffer used after release or transfer, released twice, released while
  borrowed, or two conflicting borrows that the compiler accepted.
- A crash or memory error in the module reader on a damaged file.
- A module reading files outside the allowed folders.
- The compiler writing or running something the user did not ask for.

Leaks and wrong results without memory unsafety are ordinary bugs.

## A useful report

- The commit (`git rev-parse HEAD`), the operating system and the clang version.
- The smallest program that shows the problem, and the exact command.
- What happened and what you expected; VM, native, or both.
- For an ownership or memory defect: the output with `--check-memory` as well.

## Reporting

Private vulnerability reporting is not enabled on this repository, and no private address is
published. Open a [GitHub issue](https://github.com/salamanetwork/nawa/issues) that says you have a
security problem **without the details**, and the owner will arrange a private channel. Do not post
an example that exploits an unfixed problem: others could use it before there is a fix.
