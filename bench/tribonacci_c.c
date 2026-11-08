#include <stdint.h>
int main(void) {
    int64_t a = 0, b = 0, c = 1, i = 0;
    while (i < 1000000) { int64_t t = a + b + c; a = b; b = c; c = t; i++; }
    return (int)(c % 100000);
}
