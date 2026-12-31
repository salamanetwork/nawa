# A NAWA library called from C

[العربية](README.ar.md) | The design: [exports](../../docs/en/EXPORTS-RFC.md)

`shapes.nw` is the library, `main.c` the host. **Experimental.** A fatal NAWA error (an index out of
bounds, an overflow, a failed `assert`) ends the whole host process.

Run these in this folder. They need `nawa` (with `nawa-front`) and Clang 23.

## Linux: object file

```sh
nawa setup runtime
nawa build shapes.nw --emit-object -o shapes.o --emit-header shapes.h
clang main.c shapes.o runtime/libnawart.a $(cat runtime/clang.args) -o host
./host
```

## Linux: shared library

```sh
nawa build shapes.nw --shared -o libshapes.so --emit-header shapes.h
clang main.c -L. -lshapes -Wl,-rpath,'$ORIGIN' -o host
./host
```

## Windows (PowerShell): object file

```powershell
nawa setup runtime
nawa build shapes.nw --emit-object -o shapes.obj --emit-header shapes.h
clang main.c shapes.obj runtime\nawart.lib @(Get-Content runtime\clang.args) -o host.exe
.\host.exe
```

## Windows (PowerShell): DLL

```powershell
nawa build shapes.nw --shared -o shapes.dll --emit-header shapes.h
clang main.c shapes.lib -o host.exe
.\host.exe
```

The host prints:

```text
area of the square: 16.0
bounds: (0.0, 0.0) to (4.0, 4.0)
bounds of nothing: -1
corner of the library's rectangle: (3.0, 2.5)
```
