#include <stdint.h>
int main(void) {
    int64_t sum = 0;
    int64_t i = 0;
    while (i < 10000000) {
        if (i > 5000000) { sum = sum + (i - 5000000); } else { sum = sum + (5000000 - i); }
        i = i + 1;
    }
    return sum;
}
