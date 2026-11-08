#include <stdint.h>
int main(void) {
    int64_t sum = 0;
    int64_t i = 0;
    while (i < 10000000) {
        int64_t c = (i < 5) ? i : 5; sum = sum + c;
        i = i + 1;
    }
    return sum;
}
