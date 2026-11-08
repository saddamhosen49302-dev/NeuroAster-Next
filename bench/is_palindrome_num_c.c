#include <stdint.h>
int64_t is_pal(int64_t n) {
    int64_t x = n, r = 0;
    while (x > 0) { r = r * 10 + (x % 10); x /= 10; }
    return (r == n) ? 1 : 0;
}
int main(void) {
    int64_t count = 0, i = 1;
    while (i < 1000000) { count += is_pal(i); i++; }
    return (int)count;
}
