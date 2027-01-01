# FFI Phase 3: native callbacks (RFC)

[English](FFI-CALLBACKS-RFC.md) | [العربية](../ar/FFI-CALLBACKS-RFC.md)

Status: **Proposed, not approved.** Nothing here is implemented. It builds on [Callbacks](CALLBACKS.md),
[the C ABI](FFI-ABI.md) and [exports](EXPORTS-RFC.md).

## 1. Motivation and scope

C libraries take functions: sort comparators, visitors, progress and event handlers. NAWA cannot pass
one today. The four kinds of use have different safety needs and are designed separately.

| kind | when C calls it | proposal |
| --- | --- | --- |
| A. synchronous | only while the foreign call runs, same thread | implement first |
| B. retained | C keeps the pointer | later, with explicit registration |
| C. after return | during a later foreign call, same thread | later, same mechanism as B |
| D. foreign thread | from another OS thread | not before NUCA; detected and fatal |

## 2. Facts the design rests on

- A function value is a heap object: code, number, captured values. The collector does not move
  objects, and finds roots through frames that compiled code links.
- A NAWA error is a flag that compiled code checks; nothing unwinds. A function type cannot say
  `throws`. A fatal error ends the process.
- Tasks are green threads on one OS thread.
- A library refuses a second thread and reentry into an export.

## 3. Syntax

```nawa
// A C function pointer. "context" marks the void* that C hands back
external function qsort_r(items as RawPointer, count as UnsignedInteger64, size as UnsignedInteger64,
    compare as external function(RawPointer, RawPointer, context) as Int32, data as context);

unsafe
    qsort_r(items, count, 4, function(a as RawPointer, b as RawPointer) as Int32 => order(a, b));
end
```

- `external function(...) as T` is a type: a C function pointer. It uses existing words.
- `context` is a word that means something only inside such a signature. It marks the parameter of the
  callback, and the parameter of the foreign function, that carry the user data. The NAWA caller does
  not write that argument; the compiler fills it.
- Without `context` in the signature, only a top-level function (no captures) or `null` may be given.
- A nullable pointer is written with a `type` alias and `?`. A value that came from C may be called only
  inside `unsafe`, after the null check.

Alternatives considered: a library call `FFI.callback(f)` that returns the pointer and the context
(more visible, but lets both escape); machine code generated at run time so that C needs no context
(needs executable memory; not proposed).

## 4. Types and signatures

Parameters and result: the C-compatible types of [FFI-ABI](FFI-ABI.md), that is numbers, `Bool`,
characters, `Pointer`, `Pointer?` and `RawPointer`. No `String`, `Array`, object, record by value,
owned buffer or view. No `throws`. The function given must match exactly; there is no conversion.
The calling convention is the platform's C convention.

## 5. How a synchronous callback works

1. The compiler writes one static C function per signature (the wrapper). No run-time code generation.
2. Before the foreign call the runtime takes a slot in a callback table: the function value (a root),
   the thread, a generation number.
3. The context given to C is not an address: it encodes the slot and generation.
4. The wrapper checks the thread, slot and generation, validates arguments as export wrappers do
   (`Char`, non-null pointers), and calls the function value.
5. After the foreign call returns, the slot is freed and its generation advanced.

A C library that keeps the pointer and calls it later therefore meets a fatal message, not freed
memory, as long as it passes the context it was given. The check is not a proof: C can pass any value,
and a wrapper without a context cannot check anything. Retaining a synchronous callback is undefined
behaviour at the trust boundary and is documented as such.

## 6. Reentry, tasks, errors, ownership

- Inside a callback, NAWA code may call functions and other `external` functions, including ones that
  take callbacks; slots nest.
- A library's export called from inside its own callback still answers `NAWA_REENTRANT`.
- A callback may not wait, send, receive or pause: the scheduler would run other tasks with C frames in
  the middle of a call. This is a fatal error with its line. Open question: whether the checker can
  refuse it earlier.
- A fatal error inside a callback ends the process; C's frames are not unwound. No NAWA error crosses.
- A C++ exception or `longjmp` through the wrapper is undefined behaviour.
- The function value may capture managed objects. It cannot capture owned buffers or views, by the
  rules that exist today. Pointers that C passes in are valid only as long as C says.
- Recursion depth and stack checks apply to the wrapper as to any call.

## 7. Calling C function pointers

A value of an `external function` type received from C (as a result or an export parameter) is called
like a function, inside `unsafe`. NAWA cannot check its real signature: a wrong declaration is
undefined behaviour. A C host may pass its own function and `void*` to an export in the same way.

## 8. Retained callbacks (later)

An owned value, `ForeignCallback`, made from a function value, that gives the pointer and context and
must be closed after C has forgotten them. It follows the ownership rules (it cannot be copied; it is
closed at scope end). Closing frees the slot, so a late call is detected. C must call only on the owner
thread and only while NAWA is inside a foreign call. The design of `ForeignCallback` needs its own
review.

## 9. Implementation plan (kind A only)

| step | work | gate |
| --- | --- | --- |
| 3.0 | parser and checker: the type, `context`, refusals | negative tests |
| 3.1 | runtime: callback table, thread and generation checks, no-scheduling guard | runtime tests |
| 3.2 | LLVM: wrappers per signature, external calls, header types for exports | `--check-memory`, GC stress |
| 3.3 | calling C function pointers, nullable ones | C fixtures |
| 3.4 | documentation in both languages, measurements, independent review | full gate, both systems |

The VM, the REPL and the legacy front end keep refusing `external`. If the module format needs a new
type, that is a new NIR version; it is to be decided when this RFC is approved.

## 10. Validation

C fixtures on Linux and Windows: C calls a NAWA function; integers, floats, narrow types and pointers
in and out; results; two callbacks at once; a null function pointer both ways; context data; many
repeated calls; nested calls; GC stress with allocations inside the callback; `qsort_r`/`qsort_s`.
Refusals: wrong signature, captures without `context`, waiting inside a callback, a kept pointer called
after return, a call from another thread. A C++17 client that passes a function and `void*` through
`extern "C"` to an export.

## 11. Open questions

1. Is `context` acceptable as a contextual word?
2. `qsort_r` and `qsort_s` order their parameters differently: fixtures need a C wrapper, or the
   signature must allow `context` in any position (proposed: any position).
3. Should kind A be allowed from a task that is not the main one? Proposed: yes, with the
   no-scheduling guard.
