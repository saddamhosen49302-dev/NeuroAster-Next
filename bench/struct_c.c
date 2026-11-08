#include <stdint.h>
typedef struct { int64_t x, y; } P;
int main(void) {
    P p = { 0, 0 };
    int64_t i = 0;
    while (i < 5000000) { p.x += 1; p.y += 2; i++; }
    return (int)(p.x + p.y);
}
