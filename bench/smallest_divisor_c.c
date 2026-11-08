#include <stdint.h>
int64_t smallest_div(int64_t n) {
    int64_t d = 2;
    while (d * d <= n) { if (n % d == 0) return d; d++; }
    return n;
}
int main(void) {
    int64_t sum = 0, i = 2;
    while (i < 500000) { sum += smallest_div(i); i++; }
    return (int)(sum % 10000);
}
