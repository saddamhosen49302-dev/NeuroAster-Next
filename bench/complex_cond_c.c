#include <stdint.h>
int main(void) {
    int64_t i = 0, count = 0;
    while (i < 10000000 && i >= 0 && count < 10000000) {
        if (i > 0 && i < 10000000 && i != 5000000) count++;
        i++;
    }
    return (int)count;
}
