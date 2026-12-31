#include <stdint.h>
#include <stddef.h>
int64_t c_fill32(int32_t *d, int64_t n) { if ((uintptr_t)d % _Alignof(int32_t)) return -1; for (int i=0;i<n;i++) d[i]=i*-3; return n; }
int64_t c_fill(double *d, int64_t n) { if ((uintptr_t)d % _Alignof(double)) return -1; for (int i=0;i<n;i++) d[i]=i+0.5; return n; }
int64_t c_bytes(uint8_t *d, int64_t n) { for (int i=0;i<n;i++) d[i]=(uint8_t)(250+i); return n; }
int64_t c_copy(uint16_t *to, const uint16_t *from, int64_t n) { for (int i=0;i<n;i++) to[i]=from[i]+1; return n; }
int64_t c_address(const int64_t *d) { return ((uintptr_t)d % 8) == 0 && d != NULL; }
void c_chars(uint32_t *d, uint32_t v) { d[0]=v; }
