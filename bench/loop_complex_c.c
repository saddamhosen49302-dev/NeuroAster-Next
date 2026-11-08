#include <stdint.h>
int main(void) {
    int64_t sum = 0;
    int64_t i = 0;
    while (i < 10000000) {
        int64_t a = i + 1; int64_t b = a * 2; sum = sum + (b / 2) - a;
        i = i + 1;
    }
    return sum;
}
