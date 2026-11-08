#include <stdint.h>
int64_t add3(int64_t a, int64_t b, int64_t c) { return a + b + c; }
int main(void) {
    int64_t sum = 0; int64_t i = 0;
    while (i < 10000000) { sum = sum + add3(i, 1, 2); i = i + 1; }
    return sum;
}