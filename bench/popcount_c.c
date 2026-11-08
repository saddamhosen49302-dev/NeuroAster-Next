#include <stdint.h>
int main(void) {
    int64_t total = 0, i = 1;
    while (i < 1000000) {
        int64_t x = i, count = 0;
        while (x > 0) { if (x % 2 == 1) count++; x /= 2; }
        total += count;
        i++;
    }
    return (int)total;
}
