# RFC: a runtime linking exception

[English](RUNTIME-EXCEPTION-RFC.md) | [العربية](../ar/RUNTIME-EXCEPTION-RFC.md)

**Status: Proposed, not adopted.** The license stays `MIT OR Apache-2.0`. This page contains no legal
text to adopt and is not legal advice.

## The question

A compiled program contains NAWA's runtime and the parts of the standard library it uses. Whoever
distributes it must keep their license text and notices. An exception would remove that duty for
those parts.

## Benefits

- A compiled program could be shipped with no NAWA notice.
- It is simpler for closed, embedded and industrial products.
- Other projects do this: LLVM adds the LLVM exception to Apache-2.0, and GCC has its Runtime Library
  Exception.

## Limits

- It can cover only material whose copyright holders agree. It **cannot** remove the duties for the
  Rust standard library, other third-party code, the system's libraries or libraries you link.
  A program would therefore still carry notices for those.
- Contributions made before it need the agreement of their authors.
- With a dual license, both branches must be considered: an exception on Apache-2.0 alone does not
  change the MIT branch, which also asks for its notice to be kept.

## Before any adoption

1. A decision of the owner.
2. A text based on an established exception, reviewed by a lawyer.
3. A statement of exactly which files it covers.
4. An updated contribution policy, so new work is offered with the exception.
