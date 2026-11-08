#include <stdint.h>
int64_t is_pow2(int64_t n) {
    int64_t x = n;
    if (x <= 0) return 0;
    while (x > 1) {
        if (x % 2 != 0) return 0;
        x /= 2;
    }
    return 1;
}
int main(void) {
    int64_t count = 0, i = 1;
    while (i < 10000000) { count += is_pow2(i); i++; }
    return (int)count;
}
