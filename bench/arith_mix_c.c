#include <stdint.h>
int main(void) {
    int64_t x = 0, i = 0;
    while (i < 10000000) {
        x = x + i;
        x = x - (i / 2);
        x = x * 2;
        x = x / 2;
        i++;
    }
    return (int)x;
}
