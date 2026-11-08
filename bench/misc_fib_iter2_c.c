#include <stdint.h>
int main(void) {
    int64_t a = 0, b = 1, i = 0, sum = 0;
    while (i < 30) { sum = sum + a; int64_t t = a + b; a = b; b = t; i = i + 1; }
    return sum;
}