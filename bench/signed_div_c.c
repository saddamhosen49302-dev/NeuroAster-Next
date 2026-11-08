#include <stdint.h>
int main(void) {
    int64_t sum = 0, i = 1;
    while (i < 10000000) { sum += 1000000 / (i + 1); i++; }
    return (int)sum;
}
