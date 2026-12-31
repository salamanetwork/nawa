/* The C side of tests/native/strings.nw */
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

/* Copies "text" with its ASCII letters in capitals; gives the bytes written */
int64_t c_shout(const uint8_t *text, uint8_t *out, int64_t capacity) {
    int64_t n = 0;
    for (; text[n] && n < capacity; n++)
        out[n] = text[n] >= 'a' && text[n] <= 'z' ? (uint8_t)(text[n] - 32) : text[n];
    return n;
}

/* Made with C's allocator: "c_free" gives it back */
uint8_t *c_greeting(void) {
    static const char said[] = "hello \xD9\x85\xD8\xB1\xD8\xAD\xD8\xA8\xD8\xA7";
    uint8_t *made = malloc(sizeof said);
    if (made) memcpy(made, said, sizeof said);
    return made;
}

/* "hi " and a character that takes two code units */
const uint16_t *c_wide_greeting(void) {
    static const uint16_t said[] = { 'h', 'i', ' ', 0xD83D, 0xDE00, 0 };
    return said;
}

void c_free(void *data) { free(data); }
