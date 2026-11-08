#include <stdint.h>
int main(void) {
    int64_t sum = 0;
    int64_t i = 0;
    while (i < 10000000) {
        int64_t a = i; int64_t b = 100; sum = sum + a + b;
        i = i + 1;
    }
    return sum;
}
