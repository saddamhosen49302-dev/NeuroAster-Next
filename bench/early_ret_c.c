#include <stdint.h>
int64_t classify(int64_t x) {
    if (x < 0) return -1;
    if (x == 0) return 0;
    if (x < 10) return 1;
    if (x < 100) return 2;
    return 3;
}
int main(void) {
    int64_t sum = 0, i = 0;
    while (i < 5000000) {
        sum += classify(i % 200);
        i++;
    }
    return (int)sum;
}
