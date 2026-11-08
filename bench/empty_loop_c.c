#include <stdint.h>
int main(void) {
    int64_t i = 0;
    while (i < 100000000) { i++; }
    return (int)i;
}
