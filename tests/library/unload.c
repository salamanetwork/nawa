// A library that has started stays in memory, whatever the host asks
#include <stdint.h>
#include <stdio.h>

typedef int32_t (*Start)(void);

#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
int main(int argc, char **argv) {
    HMODULE library = argc > 1 ? LoadLibraryA(argv[1]) : NULL;
    if (!library) return 2;
    Start start = (Start)(void *)GetProcAddress(library, "lib_init");
    int32_t (*host)(void) = (int32_t (*)(void))(void *)GetProcAddress(library, "nawa_rt_start");
    if (!start || host) return 3;
    if (start() != 0) return 4;
    FreeLibrary(library);
    char name[MAX_PATH];
    const char *last = argv[1];
    for (const char *p = argv[1]; *p; p++)
        if (*p == '\\' || *p == '/') last = p + 1;
    snprintf(name, sizeof name, "%s", last);
    if (!GetModuleHandleA(name)) return 5;
    puts("stays");
    return 0;
}
#else
#include <dlfcn.h>
int main(int argc, char **argv) {
    void *library = argc > 1 ? dlopen(argv[1], RTLD_NOW | RTLD_LOCAL) : NULL;
    if (!library) return 2;
    Start start = (Start)dlsym(library, "lib_init");
    if (!start || dlsym(library, "nawa_rt_start")) return 3;
    if (start() != 0) return 4;
    dlclose(library);
    if (!dlopen(argv[1], RTLD_NOW | RTLD_NOLOAD)) return 5;
    puts("stays");
    return 0;
}
#endif
