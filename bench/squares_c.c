#include <stdint.h>
int main(void) {
    int64_t sum = 0, i = 0;
    while (i < 10000000) { sum += i * i; i++; }
    return (int)sum;
}
