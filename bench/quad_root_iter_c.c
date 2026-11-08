#include <stdint.h>
int64_t sqrt_int(int64_t n) {
    if (n == 0) return 0;
    int64_t x = n, prev = 0, guard = 0;
    while (x != prev) {
        prev = x;
        x = (x + n / x) / 2;
        guard++;
        if (guard > 100) return x;
    }
    return x;
}
int main(void) {
    int64_t sum = 0, i = 1;
    while (i < 100000) { sum += sqrt_int(i * 100); i++; }
    return (int)sum;
}
