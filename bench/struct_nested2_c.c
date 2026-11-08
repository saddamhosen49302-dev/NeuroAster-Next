#include <stdint.h>
typedef struct { int64_t x; int64_t y; } Point;
typedef struct { Point p1; Point p2; } Line;
int main(void) {
    int64_t sum = 0; int64_t i = 0;
    while (i < 100000) {
        Line l = (Line){ .p1 = (Point){ .x = i, .y = 0 }, .p2 = (Point){ .x = 0, .y = 1 } };
        sum = sum + l.p1.x + l.p2.y;
        i = i + 1;
    }
    return sum;
}