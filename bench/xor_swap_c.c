#include <stdint.h>
int main(void) {
    int64_t a = 12345, b = 67890, i = 0;
    while (i < 5000000) { a ^= b; b ^= a; a ^= b; i++; }
    return (int)(a + b);
}
