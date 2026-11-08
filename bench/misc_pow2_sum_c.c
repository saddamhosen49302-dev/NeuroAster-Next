#include <stdint.h>
int main(void) {
    int64_t sum = 0; int64_t i = 0; int64_t p = 1;
    while (i < 30) { sum = sum + p; p = p * 2; i = i + 1; }
    return sum;
}