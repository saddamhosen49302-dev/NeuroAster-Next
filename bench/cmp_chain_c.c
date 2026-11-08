#include <stdint.h>
int main(void) {
    int64_t count = 0, i = 0;
    while (i < 10000000) {
        if (i > 100) count++;
        if (i < 50000) count++;
        if (i == 12345) count++;
        if (i >= 9000) count++;
        i++;
    }
    return (int)count;
}
