#include <stdint.h>
typedef struct { int64_t x; int64_t y; int64_t z; } T;
int main(void) {
    int64_t sum = 0; int64_t i = 0;
    while (i < 10000000) {
        T t = (T){ .x = i, .y = 2, .z = 3 };
        sum = sum + t.x + t.y + t.z;
        i = i + 1;
    }
    return sum;
}