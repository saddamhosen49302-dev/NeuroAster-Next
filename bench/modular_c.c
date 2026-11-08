#include <stdint.h>
int main(void) {
    int64_t x = 0, i = 0;
    while (i < 10000000) { x = (x * 31 + 17) % 1000007; i++; }
    return (int)x;
}
