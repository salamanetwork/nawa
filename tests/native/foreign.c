#include <stdint.h>
#include <stdlib.h>
int32_t *c_numbers(int64_t *count) { int32_t *p = malloc(5*sizeof *p); for (int i=0;i<5;i++) p[i]=i+1; *count=5; return p; }
typedef struct { uint8_t kind; int32_t size; } Item;
Item *c_items(void) { static Item all[2] = {{1,10},{2,20}}; return all; }
void c_free(void *p) { free(p); }
