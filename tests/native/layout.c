/* The same records in C: what tests/native/layout.nw must say of their layout */
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>

typedef struct { uint8_t a; int32_t b; uint8_t c; } Small;
typedef struct { int8_t x; int16_t y; } Pair;
typedef struct { _Bool flag; Small small; int64_t big; uint8_t tail; } Mixed;
typedef struct { float a; double b; uint16_t c; uint32_t d; uint64_t e; uint32_t f; int8_t g; } Wide;
typedef struct { Pair one; Mixed two; Pair three; } Nested;

#define S(t) (int)sizeof(t), (int)_Alignof(t)
#define O(t, f) (int)offsetof(t, f)

int main(void) {
    printf("Small %d %d %d %d\n", S(Small), O(Small, b), O(Small, c));
    printf("Pair %d %d %d\n", S(Pair), O(Pair, y));
    printf("Mixed %d %d %d %d %d\n", S(Mixed), O(Mixed, small), O(Mixed, big), O(Mixed, tail));
    printf("Wide %d %d %d %d %d %d %d %d\n", S(Wide), O(Wide, b), O(Wide, c), O(Wide, d), O(Wide, e),
           O(Wide, f), O(Wide, g));
    printf("Nested %d %d %d %d\n", S(Nested), O(Nested, two), O(Nested, three));
    printf("scalars %d %d %d %d\n", (int)sizeof(int8_t), (int)sizeof(int16_t), (int)sizeof(uint32_t),
           (int)sizeof(double));
    return 0;
}
