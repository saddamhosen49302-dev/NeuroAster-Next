#include <stdint.h>
int main(void) {
    int64_t sum = 0; int64_t i = 0;
    while (i < 10000000) {
        int64_t s = (i * (i + 1)) / 2;
        sum = sum + (s % 1000);
        i = i + 1;
    }
    return sum;
}