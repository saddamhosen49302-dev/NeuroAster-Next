#include <stdint.h>
int main(void) {
    int64_t total = 0, i = 1;
    while (i < 1000000) {
        int64_t x = i, count = 0;
        if (x & 1) count++;
        if (x & 2) count++;
        if (x & 4) count++;
        if (x & 8) count++;
        if (x & 16) count++;
        if (x & 32) count++;
        if (x & 64) count++;
        if (x & 128) count++;
        total += count;
        i++;
    }
    return (int)total;
}
