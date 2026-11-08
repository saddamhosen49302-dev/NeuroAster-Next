#include <stdint.h>
int main(void) {
    int64_t sum = 0;
    int64_t i = 0;
    while (i < 10000000) {
        if (i % 2 == 0) { sum = sum + 1; } if (i % 3 == 0) { sum = sum + 2; } if (i % 5 == 0) { sum = sum + 3; }
        i = i + 1;
    }
    return sum;
}
