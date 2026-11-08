#include <stdint.h>
static inline int64_t add1(int64_t x) { return x + 1; }
int main(void) {
    int64_t sum = 0, i = 0;
    while (i < 10000000) { sum = add1(sum); i++; }
    return (int)sum;
}
