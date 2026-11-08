#include <stdint.h>
int main(void) {
    int64_t sum = 0, i = 0;
    while (i < 5000000) {
        int64_t x = i, y = -i;
        int64_t ax = (x > 0) ? x : -x;
        int64_t ay = (y > 0) ? y : -y;
        sum += ax + ay;
        i++;
    }
    return (int)sum;
}
