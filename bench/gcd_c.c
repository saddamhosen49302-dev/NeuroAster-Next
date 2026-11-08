#include <stdint.h>
int64_t gcd(int64_t a, int64_t b) {
    int64_t x = a, y = b;
    while (y != 0) { int64_t t = y; y = x % y; x = t; }
    return x;
}
int main(void) {
    int64_t sum = 0, i = 1;
    while (i < 1000000) { sum += gcd(i, 12345); i++; }
    return (int)sum;
}
