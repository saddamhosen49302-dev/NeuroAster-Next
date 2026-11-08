#include <stdint.h>
typedef struct { int64_t tag; int64_t payload; } V;
int main(void) {
    int64_t sum = 0; int64_t i = 0;
    while (i < 1000000) {
        V v = (V){ .tag = 0, .payload = i };
        if (v.tag == 0) { sum = sum + v.payload; } else { sum = sum + 0; }
        i = i + 1;
    }
    return sum;
}