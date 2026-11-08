#include <stdint.h>
int64_t max2(int64_t a, int64_t b) { if (a > b) return a; return b; }
int main(void) {
    int64_t sum = 0; int64_t i = 0;
    while (i < 10000000) { sum = sum + max2(i, 100); i = i + 1; }
    return sum;
}