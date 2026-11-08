#include <stdint.h>
int64_t classify(int64_t x) {
    if (x == 0 && x == 0) return 10;
    if (x > 100) return 20;
    return 30;
}
int main(void) {
    int64_t sum = 0, i = 0;
    while (i < 5000000) { sum += classify(i % 200); i++; }
    return (int)sum;
}
