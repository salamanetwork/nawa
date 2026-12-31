// A C++17 program that calls the library of tests/library.rs: the header's
// declarations must link from C++, not only compile
#include <cstdio>
#include "lib.h"

int main() {
    if (lib_init() != NAWA_OK) return 1;
    Point point{1, 2, 3.0};
    shift_point(&point, 40);
    bool fine = echo_int8(-5) == -5 && echo_wide(u'x') == u'x' && echo_char(U'y') == U'y'
        && echo_bool(true) && echo_uint64(UINT64_MAX) == UINT64_MAX && point.x == 41 && call_host(41) == 42;
    if (!fine) return 2;
    if (lib_shutdown() != NAWA_OK) return 3;
    std::puts("c++ ok");
    return 0;
}
