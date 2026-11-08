#include <stdint.h>
int64_t powmod(int64_t b, int64_t e, int64_t m) {
    int64_t r = 1; int64_t bb = b % m;
    while (e > 0) {
        if (e % 2 == 1) r = (r * bb) % m;
        bb = (bb * bb) % m;
        e = e / 2;
    }
    return r;
}
int main(void) {
    int64_t sum = 0; int64_t i = 0;
    while (i < 100000) { sum = sum + powmod(2, i, 1000003); i = i + 1; }
    return sum % 1000003;
}