#include <stdint.h>
int main(void) {
    int64_t arr[10] = {0};
    int64_t sum = 0;
    int64_t i = 0;
    while (i < 10000000) { sum += arr[i - (i/10)*10]; i++; }
    return (int)sum;
}
