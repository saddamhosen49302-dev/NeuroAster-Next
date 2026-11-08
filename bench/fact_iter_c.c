#include <stdint.h>
int64_t fact(int64_t n) {
    int64_t r = 1, i = 1;
    while (i <= n) { r *= i; i++; }
    return r;
}
int main(void) {
    int64_t sum = 0, i = 1;
    while (i < 500000) { sum += fact(10) % 1000; i++; }
    return (int)sum;
}
