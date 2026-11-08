#include <stdint.h>
int main(void) {
    int64_t sum = 0; int64_t i = 0;
    while (i < 1000000) {
        int64_t n = i + 1; int64_t m = 10;
        while (n > 0) { int64_t d = n % 10; if (d < m) m = d; n = n / 10; }
        sum = sum + m; i = i + 1;
    }
    return sum;
}