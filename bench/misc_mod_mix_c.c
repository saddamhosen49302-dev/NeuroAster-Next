#include <stdint.h>
int main(void) {
    int64_t sum = 0; int64_t i = 0;
    while (i < 10000000) {
        sum = sum + (i % 10);
        sum = sum + (i % 100);
        i = i + 1;
    }
    return sum;
}