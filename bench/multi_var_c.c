#include <stdint.h>
int main(void) {
    int64_t a = 0, b = 0, c = 0, d = 0, e = 0, i = 0;
    while (i < 5000000) {
        a += 1; b += 2; c += 3; d += 4; e += 5;
        i++;
    }
    return (int)(a + b + c + d + e);
}
