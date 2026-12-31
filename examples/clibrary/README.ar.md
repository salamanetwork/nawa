# مكتبة NAWA يناديها C

[English](README.md) | التصميم: [‏exports](../../docs/ar/EXPORTS-RFC.md)

‏`shapes.nw` هي المكتبة، و `main.c` هو الـ host. **تجريبي.** خطأ NAWA القاتل (فهرس خارج الحدود، أو
overflow، أو `assert` فاشل) ينهي عملية الـ host كلها.

نفّذ الأوامر داخل هذا المجلد. تحتاج `nawa` (ومعه `nawa-front`) و Clang 23.

## ‏Linux: ملف object

```sh
nawa setup runtime
nawa build shapes.nw --emit-object -o shapes.o --emit-header shapes.h
clang main.c shapes.o runtime/libnawart.a $(cat runtime/clang.args) -o host
./host
```

## ‏Linux: مكتبة مشتركة

```sh
nawa build shapes.nw --shared -o libshapes.so --emit-header shapes.h
clang main.c -L. -lshapes -Wl,-rpath,'$ORIGIN' -o host
./host
```

## ‏Windows (PowerShell): ملف object

```powershell
nawa setup runtime
nawa build shapes.nw --emit-object -o shapes.obj --emit-header shapes.h
clang main.c shapes.obj runtime\nawart.lib @(Get-Content runtime\clang.args) -o host.exe
.\host.exe
```

## ‏Windows (PowerShell): ‏DLL

```powershell
nawa build shapes.nw --shared -o shapes.dll --emit-header shapes.h
clang main.c shapes.lib -o host.exe
.\host.exe
```

يطبع الـ host:

```text
area of the square: 16.0
bounds: (0.0, 0.0) to (4.0, 4.0)
bounds of nothing: -1
corner of the library's rectangle: (3.0, 2.5)
```
