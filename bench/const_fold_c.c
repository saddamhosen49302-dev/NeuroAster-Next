#include <stdint.h>
int main(void) {
    int64_t sum = 0, i = 0;
    while (i < 5000000) { sum += (123 + 456 * 789 - 1000); i++; }
    return (int)sum;
}
