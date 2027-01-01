# Stdlib handoff

[English](STDLIB-HANDOFF.md) | [العربية](../ar/STDLIB-HANDOFF.md)

For work on standard library modules before they are official. It describes the compiler of the
commit named in `BUILD-INFO.txt`; nothing here is a stable release.

## Toolchain pin

The `Dist` workflow of the repository builds `nawa-linux-x64.tar.gz` and `nawa-windows-x64.zip` for
every pushed commit, with LLVM 23, and tries them on machines without Rust. Take the artifact of the
exact commit you pin (GitHub Actions, workflow `Dist`; artifacts expire under the repository's
retention setting). `BUILD-INFO.txt` records the commit, compiler, runtime ABI and NIR module
version; `SHA256SUMS` checks the files. `nawa`, `nawa-front` and `lib/Nawa` must come from the same
archive.

```text
sha256sum -c SHA256SUMS
cat BUILD-INFO.txt
./nawa --module-path /path/to/nawa-stdlib/lib program.nw
NAWA_CLANG=clang-23 ./nawa build --module-path /path/to/nawa-stdlib/lib program.nw -o program
```

Running a program needs neither Rust nor LLVM. `build` needs clang; LLVM 23 is what the archives are
tried with. CI tests also use the clang of the runner image.

## Importing experimental modules

See [Experimental modules](MODULE-PATH.md). All twenty libraries of the `stdlib/incubation` branch
(commit `b464871`) resolve through `--module-path`; `Decimal`, `Json`, `Path`, `Random` and `Text`
have the names of official modules, so the official ones are used and a note says so. Those five
candidates need either another name or a reviewed merge into the official module. This was a check
that they import and compile, not a run of their test suites.

## Generics and callbacks today

```text
Box of Int                      // classes: one copy per type argument
function first of T(xs as Array of T) as T
first of Int([1, 2])            // or first([1, 2]) when inference can decide
type Step = function(Int) as Int;
```

Callbacks: what works and what does not is the table in [Callbacks](CALLBACKS.md).

## Restrictions to plan around

Static members of a generic class cannot be called; `private` is per instantiation; there is no
operator overloading, constructor overloading, scientific notation or structural `==` on
collections. Each is in [the issue matrix](STDLIB-ISSUES.md) with its planned milestone.

## Testing

Test each module on the VM and built, and with `NAWA_GC_STRESS=1`:

```text
nawa --module-path lib test tests/X.nw
nawa build --module-path lib tests/run_X.nw -o x && NAWA_GC_STRESS=1 ./x
```
