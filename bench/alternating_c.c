#include <stdint.h>
int main(void) {
    int64_t sum = 0, sign = 1, i = 0;
    while (i < 10000000) { sum += i * sign; sign = -sign; i++; }
    return (int)sum;
}
