#include <stdint.h>
int64_t sum_digits(int64_t n) {
    int64_t x = n, s = 0;
    while (x > 0) { s += x % 10; x /= 10; }
    return s;
}
int main(void) {
    int64_t sum = 0, i = 1;
    while (i < 1000000) { sum += sum_digits(i); i++; }
    return (int)sum;
}
