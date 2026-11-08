#include <stdint.h>
int main(void) {
    int64_t sum = 0, i = 0;
    while (i < 5000000) {
        int64_t v = (i > 1000) ? 100 : 200;
        sum += v;
        i++;
    }
    return (int)sum;
}
