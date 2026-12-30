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

Memory unsafety from safe code; a crash or memory error in the module reader on a damaged file; a
module reading files outside the allowed folders; the compiler writing or running something the user
did not ask for.

## Reporting

Private vulnerability reporting is not enabled on this repository. Open a
[GitHub issue](https://github.com/salamanetwork/nawa/issues) that says you have a security problem
**without the details**, and the owner will arrange a private channel.
