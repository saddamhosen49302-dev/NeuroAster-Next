#include <stdint.h>
int64_t isqrt(int64_t n) {
    int64_t x = 0;
    while ((x + 1) * (x + 1) <= n) x++;
    return x;
}
int main(void) {
    int64_t sum = 0, i = 1;
    while (i < 500000) { sum += isqrt(i * 17); i++; }
    return (int)sum;
}
