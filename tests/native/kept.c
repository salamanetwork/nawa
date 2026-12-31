// A C library that keeps the address it was given, against the rule of NAWA,
// and hands it out later. Only for the cases of "kept.txt"
#include <stdint.h>
static int32_t *kept;
void keep(int32_t *data) { kept = data; }
int32_t *kept_address(void) { return kept; }
