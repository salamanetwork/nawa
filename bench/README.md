# Speed: `nawa` (VM) against `nawa build`

[English](README.md) | [العربية](README.ar.md)

```
cargo build --release
target/release/nawa build bench/fib.nw -o fib && ./fib      # built
target/release/nawa bench/fib.nw                            # VM
```

Measured times are recorded in [docs/LLVM.md](../docs/LLVM.md) (Arabic, historical) and, for single
features, in each feature's document. See [Testing](../docs/en/TESTING.md).
