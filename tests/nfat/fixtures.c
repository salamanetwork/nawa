#include <stdlib.h>
#include <string.h>
#include "fixtures.h"

struct nfat_counter { int64_t total; };

nfat_point nfat_point_add(nfat_point a, nfat_point b) { nfat_point r = { a.x + b.x, a.y + b.y }; return r; }
nfat_vector nfat_vector_scale(nfat_vector v, double by) { nfat_vector r = { v.x * by, v.y * by }; return r; }
nfat_big nfat_big_next(nfat_big v) { nfat_big r = { v.a + 1, v.b + 1, v.c + 1 }; return r; }
uint32_t nfat_bits_of(float value) { nfat_number n; n.real = value; return n.whole; }
int32_t nfat_has(nfat_flags set, nfat_flags one) { return (set & one) != 0; }

nfat_counter *nfat_counter_new(void) { return (nfat_counter *)calloc(1, sizeof(nfat_counter)); }
int64_t nfat_counter_add(nfat_counter *c, int64_t n) { return c->total += n; }
int64_t nfat_counter_read(const nfat_counter *c) { return c->total; }
void nfat_counter_free(nfat_counter *c) { free(c); }
