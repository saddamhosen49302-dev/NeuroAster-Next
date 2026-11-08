#include <stdint.h>
int main(void) {
    int64_t sum = 0;
    int64_t i = 0;
    while (i < 10000000) {
        int64_t x = i * 2; sum = sum + x - i;
        i = i + 1;
    }
    return sum;
}
