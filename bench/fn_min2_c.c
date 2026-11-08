#include <stdint.h>
int64_t min2(int64_t a, int64_t b) { if (a < b) return a; return b; }
int main(void) {
    int64_t sum = 0; int64_t i = 0;
    while (i < 10000000) { sum = sum + min2(i, 100000); i = i + 1; }
    return sum;
}