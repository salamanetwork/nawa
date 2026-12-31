#include <stdint.h>
#include <stdlib.h>
int64_t *c_numbers(int64_t n) { int64_t *p = malloc((size_t)n * sizeof *p); for (int64_t i = 0; i < n; i++) p[i] = i; return p; }
int64_t c_one(int64_t x) { return x + 1; }
void c_touch(int64_t *p) { p[0] += 1; }
