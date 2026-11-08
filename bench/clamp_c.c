#include <stdint.h>
int64_t clamp(int64_t x, int64_t lo, int64_t hi) {
    if (x < lo) return lo;
    if (x > hi) return hi;
    return x;
}
int main(void) {
    int64_t sum = 0, i = 0;
    while (i < 5000000) { sum += clamp(i % 200 - 100, 0, 50); i++; }
    return (int)sum;
}
