#include <stdint.h>
int64_t next_pow2(int64_t n) {
    int64_t p = 1;
    while (p < n) { p *= 2; }
    return p;
}
int main(void) {
    int64_t sum = 0, i = 1;
    while (i < 5000000) { sum += next_pow2(i); i++; }
    return (int)(sum % 10000);
}
