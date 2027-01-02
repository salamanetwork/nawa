// A C++ class behind a C ABI: no C++ type and no exception crosses it
#include <cstdint>
#include <new>
#include <vector>
#include "fixtures.h"

namespace {
class Stack {
    std::vector<int64_t> items;
public:
    void push(int64_t v) { items.push_back(v); }
    int64_t pop() { int64_t v = items.at(items.size() - 1); items.pop_back(); return v; }
};
}

extern "C" {
void *nfat_stack_new(void) { return new (std::nothrow) Stack(); }
// 0 when done, 1 when it failed
int32_t nfat_stack_push(void *s, int64_t v) {
    try { static_cast<Stack *>(s)->push(v); return 0; } catch (...) { return 1; }
}
int32_t nfat_stack_pop(void *s, int64_t *out) {
    try { *out = static_cast<Stack *>(s)->pop(); return 0; } catch (...) { return 1; }
}
void nfat_stack_free(void *s) { delete static_cast<Stack *>(s); }
}
