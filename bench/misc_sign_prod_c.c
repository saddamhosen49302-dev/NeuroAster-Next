#include <stdint.h>
int main(void) {
    int64_t sum = 0; int64_t i = 1;
    while (i < 10000000) {
        int64_t s = (i % 3 == 0) ? -1 : 1;
        sum = sum + i * s;
        i = i + 1;
    }
    return sum;
}