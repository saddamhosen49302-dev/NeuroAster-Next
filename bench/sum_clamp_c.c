#include <stdint.h>
int main(void) {
    int64_t sum = 0;
    int64_t i = 0;
    while (i < 10000000) {
        if (i > 100000) { sum = sum + 100000; } else { sum = sum + i; }
        i = i + 1;
    }
    return sum;
}
