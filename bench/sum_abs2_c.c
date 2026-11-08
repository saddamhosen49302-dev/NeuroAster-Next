#include <stdint.h>
int main(void) {
    int64_t sum = 0;
    int64_t i = 0;
    while (i < 10000000) {
        int64_t d = i - 5000000; if (d < 0) { sum = sum + (0 - d); } else { sum = sum + d; }
        i = i + 1;
    }
    return sum;
}
