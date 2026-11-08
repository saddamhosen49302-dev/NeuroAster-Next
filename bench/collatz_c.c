#include <stdint.h>
int64_t collatz_len(int64_t n) {
    int64_t x = n, len = 0;
    while (x != 1) { if (x % 2 == 0) x /= 2; else x = 3 * x + 1; len++; }
    return len;
}
int main(void) {
    int64_t max_len = 0, i = 1;
    while (i < 10000) { int64_t l = collatz_len(i); if (l > max_len) max_len = l; i++; }
    return (int)max_len;
}
