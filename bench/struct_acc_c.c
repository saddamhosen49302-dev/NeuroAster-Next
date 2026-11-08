#include <stdint.h>
typedef struct { int64_t a; int64_t b; } S;
int main(void) {
    int64_t sum = 0; int64_t i = 0;
    while (i < 10000000) {
        S s = (S){ .a = i, .b = 1 };
        sum = sum + s.a + s.b;
        i = i + 1;
    }
    return sum;
}