# Speed: `nawa` (VM) against `nawa build`

```
cargo build --release
target/release/nawa build bench/fib.nw -o fib && ./fib      # built
target/release/nawa bench/fib.nw                            # VM
```

The measured times are in `docs/LLVM.md`, section 10.
