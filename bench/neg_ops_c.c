#include <stdint.h>
int main(void) {
    int64_t sum = 0, i = 0;
    while (i < 5000000) { sum += -i; sum -= -10; i++; }
    return (int)sum;
}
