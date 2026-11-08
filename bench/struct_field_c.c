#include <stdint.h>
typedef struct { int64_t x, y, z; } Point;
int main(void) {
    Point p = { 0, 0, 0 };
    int64_t i = 0;
    while (i < 5000000) {
        p.x += 1;
        p.y += p.x;
        p.z += p.y;
        i++;
    }
    return (int)(p.x + p.y + p.z);
}
