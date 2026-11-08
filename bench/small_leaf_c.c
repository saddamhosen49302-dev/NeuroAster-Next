#include <stdint.h>
int64_t inc(int64_t x) { return x + 1; }
int main(void) {
    int64_t sum = 0, i = 0;
    while (i < 10000000) { sum = inc(sum); i++; }
    return (int)sum;
}
