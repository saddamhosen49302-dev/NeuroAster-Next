#include <stdint.h>
int main(void) {
    int64_t a = 0, b = 1, i = 0;
    while (i < 5000000) { int64_t t = a + b; a = b; b = t; i++; }
    return (int)(a % 10000);
}
