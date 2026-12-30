# RFC: reborrowing

[English](REBORROWING-RFC.md) | [العربية](../ar/REBORROWING-RFC.md)

**Status: Proposed. Not implemented, not approved for implementation.** Today a view cannot be
borrowed again. The current rules are in [Ownership](OWNERSHIP.md). This replaces the reborrowing
part of [the earlier proposal](OWNERSHIP-NEXT.md).

## Motivation

A function with a view parameter cannot pass the view on, so it cannot use a helper or call itself.

## Syntax

No new syntax. A view is written where an owner is written today:

```nawa fragment
function sum(borrow data as View of Int32, from as Int) as Int
    if from == data.length then
        return 0;
    end
    return data[from] + sum(borrow data, from + 1);    // a reborrow of a view
end
```

## Rules

| Lender | May lend | What the lender may do while the child lives |
| --- | --- | --- |
| `View` | `View` | read |
| `MutableView` | `View`, several at once | read |
| `MutableView` | `MutableView`, one | nothing, not even `length` |
| `View` | `MutableView` | **refused** |

- The child ends first: at the end of its block or call, however it is left. The lender then has its
  earlier permission again.
- A reborrow never creates an owner. A view still cannot be stored, returned, moved or captured.
- The owner stays restricted as long as any borrow made from it, directly or indirectly, lives.
- Two arguments of one call are two children of the same lender, so `two(borrow mut v, borrow mut v)`
  and `both(borrow v, borrow mut v)` are refused.

## Model

Each borrow is a node: its **kind** (shared or exclusive), its **parent** (a borrow or the owner) and
its **root allocation** (the buffer, identified by slot and generation in checked mode). Because
borrows are lexical, the living borrows of a buffer form a tree that only grows and shrinks at its
newest end. What a node may do follows from its living children:

| Living children | The node may |
| --- | --- |
| none | what its kind says |
| shared only | read |
| one exclusive | nothing |

"Suspended" and "restored" are therefore not stored states: they are read from the children.

## Static checking

`selfhost/Owned.nw` counts readers and a writer for an owner. The same two counts on every **view
name** are enough, because the child ends inside the parent's block: ending a child lowers the
parent's count and nothing else. Recursion needs nothing new: the body is checked once, with the
parameter as a fresh root view.

A single count for the **buffer** is not enough: with an exclusive child of an exclusive borrow, it
cannot tell the parent from the child.

## Run-time checking

Today a block has a reader count and a writer flag. Reborrowing needs a stack of borrows per block in
checked mode: a shared borrow may go on any top, an exclusive one only on an exclusive top, and the
end of a borrow must match the top. This finds wrong nesting, a missing end, a move or a release
while borrowed.

**Limitation:** a view is the same object as its owner, so a run-time check cannot tell **which name**
made an access. Using a suspended lender is found by the compiler only. Finding it at run time would
need a separate holder per view and its borrow identity passed with every access; that is not
proposed.

## Exceptions and cost

A borrow is ended by deferred code, as today, so `throw`, `return`, `break` and `continue` end it in
reverse order. A fatal error ends the program or the failed run; no borrow survives it. No copy and no
allocation: the child is the same buffer.

## Examples

| Code | Result |
| --- | --- |
| `inspect(borrow data)` where `data` is a `View` | accepted |
| `inspect(borrow data)` where `data` is a `MutableView` | accepted, `data` reads meanwhile |
| `change(borrow mut data)` where `data` is a `MutableView` | accepted |
| `change(borrow mut data)` where `data` is a `View` | refused |
| `data[0] = 1;` inside `borrow data as part` | refused |
| `echo! data[0];` inside `borrow mut data as part` | refused |

## Alternatives, compatibility, testing

Passing the view itself without `borrow` was rejected: the lending would not be visible at the call.
Programs that compile today keep their meaning. Implementation needs accepted and refused programs for
every row above, recursion, both exits of a loop, exceptions, and the run-time stack on the VM and
native.

## Later: partial ranges

Approved by the language owner as a direction, not for implementation. Full-buffer reborrowing comes
first. Then, in order: read-only subviews, mutable subviews, several disjoint mutable ranges (proved
at compile time where practical, checked at run time otherwise). Parallel access waits for an approved
concurrency safety model.

| Must hold | Meaning |
| --- | --- |
| Root and parent identity | a subview knows its allocation and its lender |
| Containment | it ends before its lender and cannot escape |
| Bounds | offset and length are checked without overflow; an empty range is valid and overlaps nothing |
| Permissions | the lender is suspended for what is lent, and restored on every exit, errors included |
| Zero copy | a subview reads and writes the same items |

Open: the syntax of a range, and whether the lender may still use the items outside a lent range.
