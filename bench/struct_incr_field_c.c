#include <stdint.h>
typedef struct { int64_t v; } A;
int main(void) {
    A a = (A){ .v = 0 }; int64_t i = 0;
    while (i < 10000000) { a.v = a.v + i; i = i + 1; }
    return a.v;
}