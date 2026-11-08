#include <stdint.h>
int main(void) {
    int64_t a = 0; int64_t b = 0; int64_t c = 0; int64_t i = 0;
    while (i < 10000000) {
        a = a + i;
        b = b + a;
        c = c + b;
        i = i + 1;
    }
    return c;
}