#include <stdint.h>
int main(void) {
    int64_t a = 0, b = 1, i = 0;
    while (i < 2000000) { int64_t t = 2 * b + a; a = b; b = t; i++; }
    return (int)(a % 10000);
}
