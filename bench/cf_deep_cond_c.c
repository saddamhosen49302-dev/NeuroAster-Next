#include <stdint.h>
int main(void) {
    int64_t sum = 0; int64_t i = 0;
    while (i < 10000000) {
        if (i > 0) { if (i > 10) { if (i > 100) { if (i > 1000) sum = sum + 1; } } }
        i = i + 1;
    }
    return sum;
}