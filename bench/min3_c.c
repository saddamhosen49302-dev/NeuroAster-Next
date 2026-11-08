#include <stdint.h>
int64_t min2(int64_t a, int64_t b) { return (a < b) ? a : b; }
int64_t min3(int64_t a, int64_t b, int64_t c) {
    int64_t m = min2(a, b);
    return min2(m, c);
}
int main(void) {
    int64_t sum = 0, i = 0;
    while (i < 5000000) { sum += min3(i % 100, i % 50, i % 30); i++; }
    return (int)sum;
}
