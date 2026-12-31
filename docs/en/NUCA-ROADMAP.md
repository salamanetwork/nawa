# NUCA: NAWA Unified Computing Architecture (long-term roadmap)

[English](NUCA-ROADMAP.md) | [العربية](../ar/NUCA-ROADMAP.md)

**Status: Proposed, registered only. No implementation, syntax, scheduler or runtime change.**

## Today

`spawn` starts a green thread and `Channel` carries values between them, on one operating-system thread.
A C library made by NAWA is used from one owner thread ([exports](EXPORTS-RFC.md)).

## Principles

- Prefer isolated contexts, explicit communication and transfer of ownership to shared mutable memory.
- What `spawn` does today keeps its meaning; FFI restrictions stay until a design removes them.
- Every step is its own proposal, prototype and review gate. Contracts, ownership, memory management, FFI and
  freestanding builds must stay coherent with each step.

## Order and dependencies

| Step | Topic | Needs first |
| --- | --- | --- |
| 1 | What may cross between contexts: copied, moved or immutable values | [immutability](IMMUTABILITY-RFC.md), ownership |
| 2 | Memory and GC with more than one native thread (a heap per context, or a shared collector) | 1 |
| 3 | Native threads, synchronisation and atomics | 2 |
| 4 | Tasks, futures, async/coroutines, structured concurrency, cancellation | 1, 3 |
| 5 | Thread pools, work stealing, parallel algorithms | 4 |
| 6 | Actors | 1, 4 |
| 7 | SIMD | the native representation; independent of 2-6 |
| 8 | Processes and IPC | 1, a serial form |
| 9 | GPU | 1, 7, a second back end |
| 10 | Distributed computing | 6, 8 |

FFI from several threads depends on steps 2 and 3. Freestanding builds limit which of these can exist
without a runtime.

## Gate for each step

A design with its failure and cancellation behaviour, what the compiler checks and what it cannot, a
prototype with measurements, and the owner's approval. Tests are evidence, not a proof of memory safety.
