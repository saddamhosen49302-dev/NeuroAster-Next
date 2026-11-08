#include <stdbool.h>
#include <stdint.h>
bool is_even(int64_t n);
bool is_odd(int64_t n);
bool is_even(int64_t n) { if (n == 0) return true; return is_odd(n-1); }
bool is_odd(int64_t n) { if (n == 0) return false; return is_even(n-1); }
int main(void) {
    int64_t count = 0, i = 0;
    while (i < 100000) { if (is_even(100)) count++; i++; }
    return (int)count;
}
