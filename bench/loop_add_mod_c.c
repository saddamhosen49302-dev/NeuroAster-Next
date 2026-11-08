#include <stdint.h>
int main(void) {
    int64_t sum = 0;
    int64_t i = 0;
    while (i < 10000000) {
        sum = sum + i; sum = sum % 1000003;
        i = i + 1;
    }
    return sum;
}
