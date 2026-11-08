#include <stdint.h>
int64_t rec_sum(int64_t n) { if (n <= 0) return 0; return n + rec_sum(n - 1); }
int main(void) {
    int64_t sum = 0; int64_t i = 0;
    while (i < 1000) { sum = sum + rec_sum(100); i = i + 1; }
    return sum;
}