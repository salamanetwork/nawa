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

Report a vulnerability privately with GitHub's private vulnerability reporting: open the
[Security tab](https://github.com/salamanetwork/nawa/security) of the repository and choose
**Report a vulnerability**, or go to the
[new report form](https://github.com/salamanetwork/nawa/security/advisories/new). You need a GitHub account.
The report and the discussion that follows are visible to you and to those who maintain the repository, not to
the public.

Do not put the details of an unfixed vulnerability in a public issue, pull request or discussion: others could
use them before there is a fix. No response time is promised while the project is experimental.
