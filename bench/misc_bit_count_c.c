#include <stdint.h>
int main(void) {
    int64_t sum = 0; int64_t i = 0;
    while (i < 1000000) {
        int64_t n = i; int64_t c = 0;
        while (n > 0) { c = c + (n & 1); n = n >> 1; }
        sum = sum + c; i = i + 1;
    }
    return sum;
}