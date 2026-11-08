#include <stdint.h>
int main(void) {
    int64_t x = 12345, i = 0;
    while (i < 10000000) {
        x = (x << 3) ^ (x >> 2);
        x = x | 0xABCD;
        x = x & 0xFFFF;
        i++;
    }
    return (int)x;
}
