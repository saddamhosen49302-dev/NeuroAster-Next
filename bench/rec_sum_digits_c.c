#include <stdint.h>
int64_t sum_dig(int64_t n) { if (n == 0) return 0; return (n % 10) + sum_dig(n / 10); }
int main(void) {
    int64_t sum = 0; int64_t i = 0;
    while (i < 1000000) { sum = sum + sum_dig(12345); i = i + 1; }
    return sum;
}