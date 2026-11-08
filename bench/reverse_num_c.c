#include <stdint.h>
int64_t rev(int64_t n) {
    int64_t x = n, r = 0;
    while (x > 0) { r = r * 10 + (x % 10); x /= 10; }
    return r;
}
int main(void) {
    int64_t sum = 0, i = 1;
    while (i < 1000000) { sum += rev(i); i++; }
    return (int)(sum % 10000);
}
