#include <stdint.h>
int64_t deep(int64_t n) { if (n == 0) return 0; return 1 + deep(n-1); }
int main(void) {
    int64_t sum = 0, i = 0;
    while (i < 1000) { sum += deep(1000); i++; }
    return (int)sum;
}
