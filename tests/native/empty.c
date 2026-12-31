#include <stdint.h>
// "a", U+0000 and U+00E9 in UTF-8, with no terminator
static uint8_t text[] = {0x61, 0x00, 0xC3, 0xA9, 0xFF};
uint8_t *c_bytes(int64_t *count) { *count = 4; return text; }
uint8_t *c_end(uint8_t *data, int64_t count) { return data + count; }
