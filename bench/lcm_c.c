#include <stdint.h>
int64_t gcd2(int64_t a, int64_t b) {
    int64_t x = a, y = b;
    while (y != 0) { int64_t t = y; y = x % y; x = t; }
    return x;
}
int64_t lcm(int64_t a, int64_t b) {
    if (a == 0 || b == 0) return 0;
    return (a / gcd2(a, b)) * b;
}
int main(void) {
    int64_t sum = 0, i = 1;
    while (i < 1000000) { sum += lcm(i % 100, i % 50 + 1); i++; }
    return (int)(sum % 10000);
}
