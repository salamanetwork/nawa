# FFI Phase 3: native callbacks

[English](FFI-CALLBACKS-RFC.md) | [العربية](../ar/FFI-CALLBACKS-RFC.md)

Status: **Approved on 1 January 2027 and implemented** for synchronous, same-thread callbacks (kind A
below). Retained, asynchronous and foreign-thread callbacks are **not** implemented and need their own
lifecycle design. Only built programs (`nawa build`) have any of this. The tests are
`tests/foreign_callbacks.rs` with the C and C++ files in `tests/native/callbacks`.

## 1. Kinds of callback

| kind | when C calls it | state |
| --- | --- | --- |
| A. synchronous | only while the foreign call runs, same thread | implemented |
| B. retained | C keeps the pointer | not implemented |
| C. after return | during a later foreign call, same thread | not implemented |
| D. foreign thread | from another OS thread | not supported; detected |

## 2. Writing it

A callback with a context: the caller gives any NAWA function value, and it may capture variables.

```text
external function sort_with(items as Pointer of Int32, count as UnsignedInteger64,
    compare as external function(Pointer of Int32, Pointer of Int32, context) as Int32,
    data as context);

unsafe
    sort_with(items.pointer(), 6, function(a, b) as Int32
        return Int32(Int(a.read()) - Int(b.read()));
    end);
end
```

- `external function(...) as T` is the type of a C function pointer.
- `context` is a word that means something only here. Inside the type it says where C passes its
  `void*`; on a parameter of the foreign function it says which argument carries it. The caller does
  not write that argument.
- One `context` parameter serves all the callbacks that have a context. With several, each says which
  it serves: `one as context of a, two as context of b`.
- `context` may stand at any position, in both lists.
- A callback that may be absent: `type Step = external function(context) as Int;` then `Step?`. The
  caller may give `null`, and C gets NULL.

A callback without a context: only a top-level function, named in the call, or `null`.

```text
external function apply(f as external function(Int) as Int, value as Int) as Int;

unsafe
    echo! apply(square, 12);
end
```

A C function pointer that comes from C (a result, or a parameter of an export) is a value of the type.
It is called with `call`, inside `unsafe`; the context, if the type has one, is a `RawPointer?`:

```text
type Adder = external function(Int, context) as Int;
external function give_adder() as Adder;

unsafe
    var add = give_adder();
    echo! add.call(5, data);
end
```

## 3. Types

Parameters and result: numbers, `Bool`, characters, `Pointer`, `Pointer?`, `RawPointer` (see
[FFI-ABI](FFI-ABI.md)). No `String`, `Array`, object, record by value, owned buffer or view. The
function given must match exactly; `throws` is refused. The calling convention is the platform's.

## 4. How it works

- `nawa build` writes one static C function per callback. No code is made while the program runs.
- For a callback with a context, the function value is put in a table of the runtime for the time of
  the foreign call. C gets a **number** as its `void*`, never an address, and no number is used twice.
- When C calls, the number and the thread are checked before any NAWA memory is touched. A call after
  the foreign call has returned, from another thread, or with another context ends the process with a
  message.
- The function value stays a root of the collector in the frame of the caller. Calls nest.

## 5. Rules

- **A callback may not wait, sleep or switch tasks.** `Time.sleep`, `Scheduler.pause`, and `wait`,
  `send`, `receive` written in a callback are refused by the compiler (the last three only when no
  class of the program has a method of that name). Waits reached through other calls are stopped when
  they happen, with the calls that led there. This rule is for native callbacks only.
- No NAWA error enters C. A fatal error inside a callback ends the process; C's frames are not
  unwound. A C++ exception or `longjmp` through a callback is undefined behaviour.
- **A callback without a context cannot be checked for being late.** Its thread is checked. C must
  not call it except during the foreign call that got it.
- What C passes in is valid only as long as C says. With `--check-memory`, `read` on a pointer into
  memory that C owns is refused, as anywhere: use `FFI.slice`.
- A C function pointer called with a wrong declaration is undefined behaviour.

## 6. What did not change

The NIR module format stays at version 5: a function pointer is a record holding an address, like
`Pointer`. The VM, the REPL and the legacy front end refuse the syntax.

## 7. Not done

- Retained callbacks (an owned `ForeignCallback` closed after C forgets it), asynchronous and
  foreign-thread callbacks.
- A function pointer stored in a variable or a record from a NAWA name: only an argument of an
  external function is read that way.
- A callback parameter that is itself a function pointer.

The first proposal wrote a call of a C pointer as `f(x)`; it is `f.call(x)`, so that a call into C is
seen where it is made.
