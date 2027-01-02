/* NFAT acceptance fixtures (docs/en/NFAT-RFC.md). The layouts asserted here are
   what NAWA must produce on x86-64 Linux (System V) and Windows (Microsoft x64). */
#ifndef NFAT_FIXTURES_H
#define NFAT_FIXTURES_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
#define NFAT_ASSERT(c, m) static_assert(c, m)
extern "C" {
#else
#define NFAT_ASSERT(c, m) _Static_assert(c, m)
#endif

/* Target-dependent scalars */
#ifdef _WIN32
NFAT_ASSERT(sizeof(long) == 4, "long is 32 bits on Windows");
NFAT_ASSERT(sizeof(wchar_t) == 2, "wchar_t is 16 bits on Windows");
#else
NFAT_ASSERT(sizeof(long) == 8, "long is 64 bits on Linux");
#endif
NFAT_ASSERT(sizeof(size_t) == 8, "size_t is 64 bits on both");

typedef struct { int32_t x; int32_t y; } nfat_point;      /* 8 bytes: one register */
typedef struct { double x; double y; } nfat_vector;       /* 16 bytes: SysV two SSE, Win64 by reference */
typedef struct { int64_t a; int64_t b; int64_t c; } nfat_big;   /* always through memory */
typedef struct { uint8_t tag; uint8_t name[15]; int32_t count; } nfat_named;   /* inline array */
typedef union { uint32_t whole; float real; uint8_t bytes[4]; } nfat_number;
typedef enum { NFAT_READ = 1, NFAT_WRITE = 2, NFAT_APPEND = 4 } nfat_flags;

NFAT_ASSERT(sizeof(nfat_point) == 8, "point");
NFAT_ASSERT(sizeof(nfat_vector) == 16, "vector");
NFAT_ASSERT(sizeof(nfat_big) == 24, "big");
NFAT_ASSERT(sizeof(nfat_named) == 20, "named size");
NFAT_ASSERT(offsetof(nfat_named, name) == 1, "named.name");
NFAT_ASSERT(offsetof(nfat_named, count) == 16, "named.count");
NFAT_ASSERT(sizeof(nfat_number) == 4, "number");
NFAT_ASSERT(sizeof(nfat_flags) == 4, "a C enum is an int here");

/* By value, both ways */
nfat_point nfat_point_add(nfat_point a, nfat_point b);
nfat_vector nfat_vector_scale(nfat_vector v, double by);
nfat_big nfat_big_next(nfat_big v);
uint32_t nfat_bits_of(float value);
int32_t nfat_has(nfat_flags set, nfat_flags one);

/* An opaque handle: made, used and freed by the same library */
typedef struct nfat_counter nfat_counter;
nfat_counter *nfat_counter_new(void);            /* null when there is no memory */
int64_t nfat_counter_add(nfat_counter *c, int64_t n);
int64_t nfat_counter_read(const nfat_counter *c);
void nfat_counter_free(nfat_counter *c);

#ifdef __cplusplus
}
#endif
#endif
