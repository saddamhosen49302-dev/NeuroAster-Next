#include <stdint.h>
int64_t check(int64_t x) { if (x > 100) return 1; return 0; }
int main(void) {
    int64_t sum = 0; int64_t i = 0;
    while (i < 10000000) { sum = sum + check(i); i = i + 1; }
    return sum;
}