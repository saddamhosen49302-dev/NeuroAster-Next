#include <stdint.h>
int64_t mul_sub(int64_t a, int64_t b) { return a * b - a; }
int main(void) {
    int64_t sum = 0; int64_t i = 0;
    while (i < 10000000) { sum = sum + mul_sub(i, 3); i = i + 1; }
    return sum;
}