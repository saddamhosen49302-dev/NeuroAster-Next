#include <stdint.h>
int64_t classify(int64_t x) {
    if (x < 0) return 0 - 1;
    if (x == 0) return 0;
    if (x < 10) return 1;
    if (x < 100) return 2;
    return 3;
}
int main(void) {
    int64_t sum = 0; int64_t i = 0;
    while (i < 10000000) { sum = sum + classify(i); i = i + 1; }
    return sum;
}