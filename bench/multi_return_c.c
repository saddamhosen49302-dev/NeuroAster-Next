#include <stdint.h>
int64_t classify(int64_t x) {
    if (x < 0) return 1;
    if (x == 0) return 2;
    if (x < 10) return 3;
    if (x < 100) return 4;
    if (x < 1000) return 5;
    return 6;
}
int main(void) {
    int64_t sum = 0, i = 0;
    while (i < 5000000) { sum += classify(i % 5000); i++; }
    return (int)sum;
}
