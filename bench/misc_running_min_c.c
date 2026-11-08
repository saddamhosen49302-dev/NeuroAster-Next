#include <stdint.h>
int main(void) {
    int64_t m = 10000000; int64_t i = 0;
    while (i < 10000000) { if (i < m) m = i; i = i + 1; }
    return m;
}