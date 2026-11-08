#include <stdint.h>
typedef struct { int64_t a, b; } Inner;
typedef struct { Inner i1, i2; } Outer;
int main(void) {
    Outer o = { {0,0}, {0,0} };
    int64_t n = 0;
    while (n < 5000000) { o.i1.a += 1; o.i2.b += 1; n++; }
    return (int)(o.i1.a + o.i2.b);
}
