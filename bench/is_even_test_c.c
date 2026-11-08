#include <stdint.h>
int main(void) {
    int64_t count = 0, i = 0;
    while (i < 10000000) { if (i % 2 == 0) count++; i++; }
    return (int)count;
}
