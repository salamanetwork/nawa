# Getting started: install, build and distribute

[English](GETTING-STARTED.md) | [العربية](../ar/GETTING-STARTED.md)

## What you need for what

| Task | Needs |
| --- | --- |
| Build the compiler (`nawa`) | Git, stable Rust (`cargo`) |
| Build the NAWA front end (`nawa-front`) | the above, and `clang` |
| Run a program (`nawa app.nw`) | `nawa`, `nawa-front`, `lib/Nawa`. No Rust, no LLVM |
| Build a native program (`nawa build`) | also `clang` |
| Run a built program | nothing from NAWA; on Linux, a compatible glibc |
| Make a distribution | Python 3, Cargo, `clang` |

CI installs **LLVM 23.1** and that is the supported `clang`. Set `NAWA_CLANG` when it is not the
`clang` on your path.

## Build from source

Linux:

```sh
git clone https://github.com/salamanetwork/nawa.git
cd nawa
cargo build --release
target/release/nawa --legacy-front build selfhost/module.nw -o target/release/nawa-front
export NAWA_LIBRARY="$PWD/lib/Nawa"
target/release/nawa --version
```

Windows (PowerShell). `nawa-front.exe` goes next to `nawa.exe`:

```powershell
git clone https://github.com/salamanetwork/nawa.git
cd nawa
cargo build --release
.\target\release\nawa.exe --legacy-front build selfhost\module.nw -o target\release\nawa-front.exe
$env:NAWA_LIBRARY = "$PWD\lib\Nawa"
.\target\release\nawa.exe --version
```

`nawa --version` must say `front end: Nawa`. `$env:` and `export` last for the current terminal only;
add them to your profile, or use a distribution.

`cargo build` without `--release` gives a slower debug build in `target/debug`, useful while working
on the compiler.

## How the library is found

`nawa` looks for `nawa-front` and `lib/Nawa` next to itself. `NAWA_FRONT` and `NAWA_LIBRARY` name
other places. Your own modules are found from the folder of the main file: `import shop.Order;`
loads `shop/Order.nw`.

## First program

```nawa
import Nawa.IO;

function main() as Void
    echo! "Hello";
end

test "arithmetic"
    assert 2 + 2 == 4;
end
```

```text
Hello
```

```sh
nawa hello.nw           # run
nawa test hello.nw      # test
nawa build hello.nw -o hello && ./hello
nawa                    # REPL
```

## Examples

```sh
nawa examples/classes.nw
nawa examples/inventory.nw
nawa examples/everything.nw
nawa build examples/systems/reading.nw -o reading
```

## Distribution

```sh
python3 tools/dist.py dist
```

The folder gets `nawa`, `nawa-front`, `lib/Nawa` and a `README.txt`. Keep them together. Running
programs from it needs neither Rust nor LLVM. The `Dist` workflow builds it for Linux (Ubuntu 22.04)
and Windows and runs it in clean containers. It has not been tried on a user's Windows 10 or 11.

## Updating

```sh
git pull
cargo build --release
target/release/nawa --legacy-front build selfhost/module.nw -o target/release/nawa-front
```

**Always rebuild `nawa-front` after a pull.** An old one next to a new `nawa` can reject new syntax
or produce a module version that `nawa` refuses. If you use `nawac`, run `nawa setup` again too.

## Tests of the project

```sh
cargo test --release
cargo test --release --test bootstrap
python3 tools/check_docs.py target/release/nawa
```

See [Testing](TESTING.md).

## Troubleshooting

| Message or symptom | What to do |
| --- | --- |
| `the front end is not at ...` | Build `nawa-front` as above, or set `NAWA_FRONT` |
| `the library is not at ...` | Set `NAWA_LIBRARY` to the `lib/Nawa` folder |
| `cannot run 'clang'` | Install LLVM, or set `NAWA_CLANG` to the full path |
| `module version N is not supported` | `nawa` and `nawa-front` are from different versions: rebuild both |
| A new feature gives a syntax error | Rebuild `nawa-front`; check `nawa --version` says `Nawa` |
| `use 'nawa build'` | The feature (pointers, unsafe, FFI) exists in native builds only |
| On Linux, a distribution does not start | The system's glibc is older than the one it was built on |
