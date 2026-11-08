#include <stdint.h>
int main(void) {
    int64_t x = 1, i = 0;
    while (i < 10000000) {
        x = x << 1;
        x = x >> 1;
        x = x << 2;
        x = x >> 2;
        i++;
    }
    return (int)x;
}
