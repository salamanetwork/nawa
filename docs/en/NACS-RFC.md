# NACS: NAWA Advanced Contract System

[English](NACS-RFC.md) | [العربية](../ar/NACS-RFC.md)

Identifier: NACS. Status: **Proposed. Audit done; no new contract semantics are approved or implemented.**

## Audit: what contracts do today

| Place | `requires` / `ensures` |
| --- | --- |
| Functions and methods | Checked at run time. A failure stops the program and `catch` does not receive it |
| Overriding methods | The parent's `requires` still runs |
| Interfaces | Conditions written in an interface bind every class that implements it |
| A named function used as a value | Its conditions run at every call through the value |
| Classes, records, structs | `invariant` after construction and after calls from outside |
| Constructors | Supported, with the limits in [Generics and constructors](GENERICS-AND-CONSTRUCTORS.md) |
| Lambdas | **Not accepted** by the parser |
| Function types | Carry parameters, result and `throws`. **They carry no conditions** |
| Functions with owned or borrowed buffers | **Refused**; see [the proposal](CONTRACTS-RFC.md) |

## Gaps

1. **A function type states no condition.** Code that takes a callback cannot say what it requires of it or
   may assume about it. The only check is the one the passed function runs itself.
2. **A lambda cannot state a condition.** The workaround is a named function.
3. **Buffers and borrowed values** can have no contract, and cannot be used inside a lambda.
4. **Whether a function value outlives a call** is not part of any type. Ownership rules therefore refuse
   rather than reason, and retained C callbacks stay out of scope.

## Proposal, in stages, each needing approval

| Stage | Change | Compatibility | Safety question |
| --- | --- | --- | --- |
| N1 | `requires` and `ensures` on block lambdas, checked like a function's | Refused today, so no program changes | What `old` may read when a captured variable changes |
| N2 | Buffer contracts as in [CONTRACTS-RFC](CONTRACTS-RFC.md) | Refused today | A condition must not move or keep a borrow |
| N3 | A mark on a function-typed parameter: it is not kept after the call | A new word in a signature | Must be verified, not trusted; it is what borrowing into a lambda needs |
| N4 | Conditions on function types | New forms | When they are checked, how they combine with the passed function's own, and variance |

N1 is the smallest and independent. N3 belongs together with [reborrowing](REBORROWING-RFC.md) and retained
callbacks. N4 should not be designed before N1 has been used.

## Rules any stage keeps

No existing check is weakened or skipped to let a value fit a type. A failed contract stays fatal. Conditions
are never proved away silently. Depends on: [function values](CALLBACKS.md), [ownership](OWNERSHIP.md).
