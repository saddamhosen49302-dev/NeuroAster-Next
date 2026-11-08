#include <stdint.h>
int64_t mod_pow(int64_t base, int64_t exp, int64_t m) {
    int64_t result = 1, b = base % m, e = exp;
    while (e > 0) {
        if (e % 2 == 1) result = (result * b) % m;
        b = (b * b) % m;
        e /= 2;
    }
    return result;
}
int main(void) {
    int64_t sum = 0, i = 1;
    while (i < 500000) { sum += mod_pow(i, 12345, 1000007); i++; }
    return (int)(sum % 1000);
}
