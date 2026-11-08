#include <stdint.h>
int64_t digits(int64_t n) {
    if (n == 0) return 1;
    int64_t x = n, count = 0;
    while (x > 0) { x /= 10; count++; }
    return count;
}
int main(void) {
    int64_t sum = 0, i = 1;
    while (i < 1000000) { sum += digits(i); i++; }
    return (int)sum;
}
