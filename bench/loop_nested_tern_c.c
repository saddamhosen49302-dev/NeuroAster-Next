#include <stdint.h>
int main(void) {
    int64_t sum = 0;
    int64_t i = 0;
    while (i < 10000000) {
        int64_t c = (i > 100) ? ((i < 200) ? 10 : 5) : 1; sum = sum + c;
        i = i + 1;
    }
    return sum;
}
