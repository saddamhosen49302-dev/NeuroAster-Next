#include <stdint.h>
int64_t collatz_steps(int64_t n) {
    int64_t c = 0; int64_t x = n;
    while (x > 1) {
        if (x % 2 == 0) x = x / 2; else x = 3 * x + 1;
        c = c + 1;
    }
    return c;
}
int main(void) {
    int64_t sum = 0; int64_t i = 1;
    while (i < 100000) { sum = sum + collatz_steps(i); i = i + 1; }
    return sum;
}