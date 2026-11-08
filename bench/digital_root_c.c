#include <stdint.h>
int64_t root(int64_t n) {
    int64_t x = n;
    while (x >= 10) {
        int64_t s = 0;
        while (x > 0) { s += x % 10; x /= 10; }
        x = s;
    }
    return x;
}
int main(void) {
    int64_t sum = 0, i = 1;
    while (i < 500000) { sum += root(i); i++; }
    return (int)sum;
}
