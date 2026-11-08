#include <stdint.h>
int main(void) {
    int64_t sum = 0;
    int64_t i = 0;
    while (i < 10000000) {
        if (i > 100) { if (i < 200) { sum = sum + 5; } else { sum = sum + 1; } }
        i = i + 1;
    }
    return sum;
}
