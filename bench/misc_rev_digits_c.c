#include <stdint.h>
int main(void) {
    int64_t sum = 0; int64_t i = 1;
    while (i < 100000) {
        int64_t n = i; int64_t r = 0;
        while (n > 0) { r = r * 10 + (n % 10); n = n / 10; }
        sum = sum + r; i = i + 1;
    }
    return sum;
}