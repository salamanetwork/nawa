# Function values: open design points (RFC)

[English](CALLBACK-CONTRACTS-RFC.md) | [العربية](../ar/CALLBACK-CONTRACTS-RFC.md)

Status: **Proposed, not approved.** Nothing here is implemented.

Motivation: the audit in [Callbacks](CALLBACKS.md) found limits that cannot be removed without a
change to the language.

## 1. Errors in function types

Syntax: `function(Int) as Int throws ParseError`. A function type without `throws` stays as today and
accepts only functions that cannot throw. A call through a type with `throws` must be handled like a
call of a throwing function. A value that cannot throw may be given where a throwing one is expected,
never the opposite. Open question: how a generic function passes on "whatever its callback throws".
Until then a callback returns `Result of T`.

## 2. Grouping a function type

`(function(Int) as Int)?`: parentheses around a type, so that a nullable function value needs no
`type` alias. No change to the meaning of existing types (`function(Int) as Int?` returns a nullable
number).

## 3. Method references

`object.method` as a value that keeps the object, evaluated once; `Class.method` for a static one.
Refused for methods that change a `struct`, borrow, or take `ref`. A lambda does all of this today.

## 4. Inference for generic functions copied per type

Reading `T` from the arguments before the copy is made needs type information at a stage that does not
have it today. It is a change of the compiler's order of work, not of the language.

## 5. Buffers and borrowed values in lambdas

Allowing them needs the ownership rules to know whether a function value can outlive the call. It
should be designed together with FFI Phase 3, which asks the same question for C.

Compatibility: 1 to 3 add forms that are refused today; no existing program changes. Safety: 1 and 5
must not erase a contract to make a call fit.
