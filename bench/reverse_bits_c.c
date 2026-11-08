#include <stdint.h>
int main(void) {
    int64_t total = 0, i = 1;
    while (i < 100000) {
        int64_t x = i, rev = 0;
        while (x > 0) { rev = rev * 2 + (x % 2); x /= 2; }
        total += rev;
        i++;
    }
    return (int)total;
}
