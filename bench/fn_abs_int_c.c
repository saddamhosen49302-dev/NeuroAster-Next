#include <stdint.h>
int64_t my_abs(int64_t x) { if (x < 0) return 0 - x; return x; }
int main(void) {
    int64_t sum = 0; int64_t i = 0;
    while (i < 10000000) { sum = sum + my_abs(i - 5000000); i = i + 1; }
    return sum;
}