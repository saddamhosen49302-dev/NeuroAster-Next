#include <stdint.h>
int64_t h(int64_t x) { return x + 1; }
int64_t g(int64_t x) { return x * 2; }
int64_t f(int64_t x) { return x - 3; }
int main(void) {
    int64_t sum = 0, i = 0;
    while (i < 5000000) { sum = f(g(h(sum))); i++; }
    return (int)sum;
}
