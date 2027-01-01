#include <cstdint>
#include <cstdio>
#include "steps.h"

extern "C" {
static int32_t add(int32_t value, void *data) {
    int32_t *sum = static_cast<int32_t *>(data);
    *sum += value;
    return *sum;
}
}

int main() {
    if (steps_init() != NAWA_OK) return 1;
    int32_t sum = 0;
    int32_t got = apply_steps(add, &sum, 5);
    std::printf("%d %d %lld\n", got, sum, static_cast<long long>(library_sum(4)));
    return steps_shutdown() == NAWA_OK ? 0 : 1;
}
