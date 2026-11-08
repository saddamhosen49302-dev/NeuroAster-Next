#include <stdint.h>
int main(void) {
    int64_t acc = 0, i = 0;
    while (i < 10000000) { acc += i * 3; i++; }
    return (int)acc;
}
