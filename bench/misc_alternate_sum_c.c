#include <stdint.h>
int main(void) {
    int64_t sum = 0; int64_t i = 0;
    while (i < 10000000) {
        int64_t s = (i % 2 == 0) ? i : -i;
        sum = sum + s; i = i + 1;
    }
    return sum;
}