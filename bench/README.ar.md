# السرعة: `nawa` (VM) مقابل `nawa build`

[English](README.md) | [العربية](README.ar.md)

```
cargo build --release
target/release/nawa build bench/fib.nw -o fib && ./fib      # built
target/release/nawa bench/fib.nw                            # VM
```

الأوقات المقاسة مسجلة في [docs/LLVM.md](../docs/LLVM.md) (عربي، سجل تاريخي)، ولكل ميزة في وثيقتها.
انظر [الاختبارات](../docs/ar/TESTING.md).
