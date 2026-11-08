#include <stdint.h>
int64_t pow_int(int64_t base, int64_t exp) {
    int64_t result = 1, i = 0;
    while (i < exp) { result *= base; i++; }
    return result;
}
int main(void) {
    int64_t sum = 0, i = 1;
    while (i < 1000000) { sum += pow_int(i % 100, 3); i++; }
    return (int)sum;
}
