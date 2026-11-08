#include <stdint.h>
int64_t classify(int64_t x) {
    if (x == 0) return 10;
    if (x == 1) return 20;
    if (x == 2) return 30;
    if (x == 3) return 40;
    return 50;
}
int main(void) {
    int64_t sum = 0, i = 0, m = 0;
    while (i < 5000000) {
        sum += classify(m);
        m += 1;
        if (m >= 5) m = 0;
        i++;
    }
    return (int)sum;
}
