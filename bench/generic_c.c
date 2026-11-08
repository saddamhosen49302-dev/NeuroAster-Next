#include <stdint.h>
static inline int64_t add_int(int64_t x, int64_t y) { return x + y; }
int main(void) {
    int64_t sum = 0, i = 0;
    while (i < 5000000) { sum = add_int(sum, i); i++; }
    return (int)sum;
}
