#include <stdint.h>
int64_t max2(int64_t a, int64_t b) { return (a > b) ? a : b; }
int64_t max3(int64_t a, int64_t b, int64_t c) {
    int64_t m = max2(a, b);
    return max2(m, c);
}
int main(void) {
    int64_t sum = 0, i = 0;
    while (i < 5000000) { sum += max3(i % 100, i % 50, i % 30); i++; }
    return (int)sum;
}
