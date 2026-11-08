#include <stdint.h>
int main(void) {
    int64_t sum = 0; int64_t i = 1;
    while (i < 1000000) {
        int64_t n = i; int64_t c = 0;
        while (n > 0) { c = c + 1; n = n / 10; }
        sum = sum + c; i = i + 1;
    }
    return sum;
}