# Reborrowing and contracts on borrowing functions

[English](OWNERSHIP-NEXT.md) | [العربية](../ar/OWNERSHIP-NEXT.md)

**Status: Superseded** by [RFC: reborrowing](REBORROWING-RFC.md) and
[RFC: contracts](CONTRACTS-RFC.md). Kept as the record of the first proposal. Nothing here is
implemented. The current rules are in [Ownership](OWNERSHIP.md).

## Reborrowing

Today a view cannot be borrowed again, so a function with a view parameter cannot pass it on.

| From | May lend | While lent, the lender |
| --- | --- | --- |
| `View` | `View` | still reads |
| `MutableView` | `View` | reads only |
| `MutableView` | `MutableView` | is not used at all |

- Written like any borrow: `inspect(borrow data);`, `borrow mut data as part ... end`.
- Lexical: the inner borrow ends with its block or call, before the outer one.
- Passing on never creates an owner, and the new view cannot be stored or returned either.
- Recursion with a view parameter becomes possible: each call is one more inner borrow.
- The pass already counts readers and a writer per name; a view would get the same two counts.

## Contracts

Today `requires` and `ensures` are refused on a function with buffers, because a failed contract
would have to release what the function owns.

| Question | Proposal |
| --- | --- |
| What may a condition read | length and items of borrowed parameters, through a read-only view |
| A `MutableView` in a condition | read only, before the body (`requires`) and after it (`ensures`) |
| `old(...)` | copies of single values only (`old(v[0])`, `old(v.length)`), never a buffer or view |
| `take` parameters | `requires` may read them; `ensures` may not, they may be gone |
| A returned buffer | `ensures` may read `result` before it is handed to the caller |
| A failing condition | must release what is owned, then fail; no borrow outlives the call |
| Order | entry: borrows begin, `requires`, `old`. Exit: `ensures`, deferred code, release, borrows end |
| Moves and reassignment | a condition can neither move nor assign |

Open question for the language owner: a contract failure is fatal today and runs no `defer`. Either
keep that (the VM releases buffers of failed runs) or let contracts throw.
