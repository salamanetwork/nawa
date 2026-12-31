// What "host_again" is for the host that only loads the library
#include <stdint.h>
int64_t host_again(int64_t what) { return what ? what + 1 : 0; }
