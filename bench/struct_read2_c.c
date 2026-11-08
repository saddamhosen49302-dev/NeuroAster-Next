#include <stdint.h>
typedef struct { int64_t a; int64_t b; } P;
int main(void) {
    int64_t sum = 0; int64_t i = 0;
    while (i < 10000000) {
        P p = (P){ .a = 5, .b = 7 };
        sum = sum + p.a * p.b;
        i = i + 1;
    }
    return sum;
}