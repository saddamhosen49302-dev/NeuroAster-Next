#include <stdint.h>
int64_t binom(int64_t n, int64_t k) {
    if (k == 0) return 1;
    if (k > n) return 0;
    int64_t r = 1, i = 0;
    while (i < k) { r = r * (n - i) / (i + 1); i++; }
    return r;
}
int main(void) {
    int64_t sum = 0, i = 0;
    while (i < 500000) { sum += binom(20, 10); i++; }
    return (int)(sum % 10000);
}
