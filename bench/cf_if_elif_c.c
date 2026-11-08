#include <stdint.h>
int main(void) {
    int64_t sum = 0; int64_t i = 0;
    while (i < 10000000) {
        if (i < 100) sum = sum + 1;
        else if (i < 1000) sum = sum + 2;
        else if (i < 10000) sum = sum + 3;
        else sum = sum + 4;
        i = i + 1;
    }
    return sum;
}