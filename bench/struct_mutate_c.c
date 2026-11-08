#include <stdint.h>
typedef struct { int64_t n; } C;
int main(void) {
    C c = (C){ .n = 0 }; int64_t i = 0;
    while (i < 10000000) { c.n = c.n + 1; i = i + 1; }
    return c.n;
}