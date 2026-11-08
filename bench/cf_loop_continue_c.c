#include <stdint.h>
int main(void) {
    int64_t sum = 0; int64_t i = 0;
    while (i < 10000000) {
        i = i + 1;
        if (i % 2 == 0) continue;
        sum = sum + i;
    }
    return sum;
}