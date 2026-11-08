#include <stdint.h>
int main(void) {
    int64_t max = 0, i = 0;
    while (i < 10000000) {
        int64_t v = (i * 7) % 99991;
        if (v > max) max = v;
        i++;
    }
    return (int)max;
}
