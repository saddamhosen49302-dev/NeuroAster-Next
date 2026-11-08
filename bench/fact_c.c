#include <stdint.h>
int64_t fact(int64_t n) { if (n <= 1) return 1; return n * fact(n-1); }
int main(void) {
    int64_t sum = 0, i = 0;
    while (i < 100000) { sum += fact(20); i++; }
    return 0;
}
