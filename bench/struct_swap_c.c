#include <stdint.h>
typedef struct { int64_t a; int64_t b; } Pair;
int main(void) {
    int64_t sum = 0; int64_t i = 0;
    while (i < 1000000) {
        Pair p = (Pair){ .a = i, .b = 1 };
        int64_t t = p.a; p.a = p.b; p.b = t;
        sum = sum + p.a;
        i = i + 1;
    }
    return sum;
}