#include <stdint.h>
int64_t sign(int64_t x) {
    if (x > 0) return 1;
    if (x < 0) return -1;
    return 0;
}
int main(void) {
    int64_t sum = 0, i = 0;
    while (i < 5000000) { sum += sign(i % 200 - 100); i++; }
    return (int)sum;
}
