#include <stdbool.h>
#include <stdint.h>
bool is_prime(int64_t n) {
    if (n < 2) return false;
    int64_t d = 2;
    while (d * d <= n) { if (n % d == 0) return false; d++; }
    return true;
}
int main(void) {
    int64_t count = 0, i = 2;
    while (i < 100000) { if (is_prime(i)) count++; i++; }
    return (int)count;
}
