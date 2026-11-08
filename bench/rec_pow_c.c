#include <stdint.h>
int64_t ipow(int64_t b, int64_t e) { if (e == 0) return 1; return b * ipow(b, e - 1); }
int main(void) {
    int64_t sum = 0; int64_t i = 0;
    while (i < 100000) { sum = sum + ipow(2, 10); i = i + 1; }
    return sum;
}