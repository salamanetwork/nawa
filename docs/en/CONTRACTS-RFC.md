# RFC: contracts on functions with owned and borrowed buffers

[English](CONTRACTS-RFC.md) | [العربية](../ar/CONTRACTS-RFC.md)

**Status: Proposed. Not implemented, not approved for implementation.** Today `requires` and
`ensures` are refused on a function with buffers. This replaces the contract part of
[the earlier proposal](OWNERSHIP-NEXT.md).

## What contracts do today (unchanged by this proposal)

- `requires` is checked on entry. `ensures` is checked only when the function returns normally.
- `ensures` runs **after** the function's deferred code. A postcondition describes the final state,
  including what `defer` changed (checked on the VM and native, 30 December 2026).
- A failed contract is **fatal**: `catch` does not receive it and no further `defer` runs.

## Principles

1. A condition reads. It never moves, assigns, lends, or allocates a buffer.
2. A buffer or view is never copied for a condition.
3. A condition keeps no borrow after it has been evaluated.
4. Contracts do not change who owns a buffer.

## What a condition may use

| Name | `requires` | `ensures` |
| --- | --- | --- |
| `borrow` and `borrow mut` parameter: `length`, items | yes | yes, the final content |
| `take` parameter | yes | **no**: it may have been moved or released |
| `result` when it is a buffer: `length`, items | | yes, before the caller has it |
| `old(x)` with a single value: `old(v[0])`, `old(v.length)` | | yes |
| `old(v)` with a buffer or view | | **no** |
| Local buffers | no | no |

In a first version a condition on such a function contains only literals, parameters, `result`,
`old`, `length`, item reads and operators: **no calls**, so it cannot have side effects.

## Order

| Step | Entry |
| --- | --- |
| 1 | arguments are evaluated; moves and borrows happen |
| 2 | `requires` |
| 3 | `old(...)` values are computed |
| 4 | the body |

| Step | Normal exit |
| --- | --- |
| 1 | the returned value is computed; a returned buffer leaves its local owner |
| 2 | deferred code runs; owned locals and `take` parameters are released |
| 3 | `ensures`, reading borrowed buffers and `result` |
| 4 | the borrows end; the result goes to the caller |

Releasing at step 2 is safe because `ensures` cannot name what is released. Step 4 keeps the borrow
rules true while `ensures` reads.

## Failures

| Category | Caught by `catch` | Cleanup |
| --- | --- | --- |
| Error thrown by the body | yes | all deferred code and releases; `ensures` is not checked |
| `requires` or `ensures` fails | no | none by the program; see below |
| Index outside a buffer in a condition or in `old` | no | the same |
| Memory-safety report (`--check-memory`) | no | the same |
| Internal runtime failure | no | the same |

After a fatal failure a built program ends and the operating system takes the memory, including a
returned buffer not yet handed over. `nawa test` and the REPL go on: the VM releases every buffer made
during the failed run, so nothing leaks into the next one. User code is not run after a fatal
failure.

## Examples

```nawa fragment
function fill(borrow mut data as MutableView of Int32, value as Int32)
    requires data.length > 0
    ensures data[0] == value and data.length == old(data.length)
    for i in 0..<data.length do
        data[i] = value;
    end
end
```

| Condition | Result |
| --- | --- |
| `ensures result.length == n` with a returned buffer | accepted |
| `ensures data[0] == old(data[0]) + 1` | accepted |
| `ensures old(data).length == 1` | refused: a view is not copied |
| `ensures taken.length > 0` for a `take` parameter | refused: it may be gone |
| `requires check(borrow data)` | refused: no calls, no borrowing |

## Implementation and tests needed

The pass that rewrites ownership must place releases before the check of `ensures` and borrow ends
after it; today both are deferred code. Tests: each row above, a failing condition in a `nawa test`
block followed by `Memory.owned()`, a `defer` that changes a borrowed buffer, VM and native.

## Testing a contract

A `test` block is the mechanism: a failed contract fails that test, the VM releases its buffers, and
the next test starts clean. No way to catch a violation is added for testing.

## Possible later policies

Turning checks off in chosen builds, or reporting and ending only one task, could be proposed later.
Each changes failure semantics and needs the owner's decision.

## Decision

The language owner keeps contract failure **fatal** for the current language version (30 December
2026). Application errors stay catchable; contract violations, memory-safety violations and runtime
corruption do not.
