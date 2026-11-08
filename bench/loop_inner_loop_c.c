#include <stdint.h>
int main(void) {
    int64_t sum = 0;
    int64_t i = 0;
    while (i < 10000000) {
        int64_t j = 0; while (j < 3) { sum = sum + j; j = j + 1; }
        i = i + 1;
    }
    return sum;
}
