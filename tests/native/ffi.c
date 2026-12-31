/* The C side of tests/native/ffi.nw */
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

int8_t c_int8(int8_t v) { return (int8_t)(v - 1); }
uint8_t c_byte(uint8_t v) { return (uint8_t)(v + 1); }
int16_t c_short(int16_t v) { return (int16_t)(v - 1); }
uint16_t c_word(uint16_t v) { return (uint16_t)(v + 1); }
int32_t c_int32(int32_t v) { return -v; }
uint32_t c_uint32(uint32_t v) { return v - 1; }
int64_t c_int64(int64_t v) { return v * 3; }
uint64_t c_uint64(uint64_t v) { return v - 1; }
bool c_not(bool v) { return !v; }
float c_float(float v) { return v / 2; }
double c_double(double v) { return v * 2; }

/* More arguments than there are registers, of both kinds, on both systems */
double c_many(int8_t a, int32_t b, double c, int16_t d, float e, int64_t f,
              double g, uint8_t h, int32_t i, float j, double k, int64_t l) {
    return a + b * 10 + c * 100 + d * 1000 + e * 10000 + f * 100000 + g + h + i + j + k + l;
}

typedef struct { uint8_t kind; int32_t size; double weight; } Item;

double c_total(const Item *items, int64_t count) {
    double total = 0;
    for (int64_t i = 0; i < count; i++) total += items[i].size * items[i].weight + items[i].kind;
    return total;
}

void c_fill(Item *items, int64_t count) {
    for (int64_t i = 0; i < count; i++) {
        items[i].kind = (uint8_t)i;
        items[i].size = (int32_t)(i + 1);
        items[i].weight = 0.5;
    }
}

int32_t *c_find(int32_t *values, int64_t count, int32_t wanted) {
    for (int64_t i = 0; i < count; i++)
        if (values[i] == wanted) return values + i;
    return NULL;
}

int32_t c_given(const int32_t *maybe) { return maybe ? *maybe : -1; }

/* C's plain "char" and the narrow types, at their edges. What C itself passes
 * ("reference") is what NAWA must pass: nothing here assumes char is signed */
int32_t c_char_value(char c) { return c; }
int32_t (*volatile char_value)(char) = c_char_value;
int32_t c_char_reference(int32_t code) { return char_value((char)code); }
char c_char_back(int32_t code) { return (char)code; }
int32_t c_wide_int8(int8_t v) { return v; }
int32_t c_wide_byte(uint8_t v) { return v; }
int32_t c_wide_short(int16_t v) { return v; }
int32_t c_wide_word(uint16_t v) { return v; }
int8_t c_narrow_int8(int32_t v) { return (int8_t)v; }
uint8_t c_narrow_byte(int32_t v) { return (uint8_t)v; }
int16_t c_narrow_short(int32_t v) { return (int16_t)v; }
uint16_t c_narrow_word(int32_t v) { return (uint16_t)v; }
