#include <stdint.h>
int main(void) {
    int64_t x = 100, i = 0;
    while (i < 5000000) {
        x = x + 7;
        x = x - 3;
        x = x * 2;
        x = x / 4;
        x = x % 1000;
        i++;
    }
    return (int)x;
}
