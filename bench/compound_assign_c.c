#include <stdint.h>
int main(void) {
    int64_t x = 0, i = 0;
    while (i < 10000000) { x += 1; x -= 1; x *= 2; x /= 2; i++; }
    return (int)x;
}
