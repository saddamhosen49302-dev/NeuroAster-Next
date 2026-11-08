#include <stdint.h>
int64_t sum8(int64_t a, int64_t b, int64_t c, int64_t d, int64_t e, int64_t f, int64_t g, int64_t h) {
    return a + b + c + d + e + f + g + h;
}
int main(void) {
    int64_t sum = 0, i = 0;
    while (i < 5000000) {
        sum += sum8(i, i+1, i+2, i+3, i+4, i+5, i+6, i+7);
        i++;
    }
    return (int)sum;
}
