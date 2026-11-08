#include <stdint.h>
int main(void) {
    int64_t total = 0, outer = 0;
    while (outer < 1000) {
        int64_t inner = 0;
        while (inner < 1000) {
            if (inner >= 500) break;
            total++;
            inner++;
        }
        outer++;
    }
    return (int)total;
}
