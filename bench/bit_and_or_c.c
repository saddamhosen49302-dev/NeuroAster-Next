#include <stdint.h>
int main(void) {
    int64_t x = 65535, i = 0;
    while (i < 10000000) {
        x &= 255;
        x |= 255;
        x ^= 12345;
        i++;
    }
    return (int)x;
}
