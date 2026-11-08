#include <stdint.h>
int main(void) {
    int64_t sum = 0, i = 1;
    while (i < 10000000) { sum += i * (i + 1) / 2; i++; }
    return (int)sum;
}
