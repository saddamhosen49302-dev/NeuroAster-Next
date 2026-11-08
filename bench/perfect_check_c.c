#include <stdint.h>
int64_t is_perfect(int64_t n) {
    int64_t s = 0, d = 1;
    while (d < n) { if (n % d == 0) s += d; d++; }
    return (s == n) ? 1 : 0;
}
int main(void) {
    int64_t count = 0, i = 2;
    while (i < 10000) { count += is_perfect(i); i++; }
    return (int)count;
}
