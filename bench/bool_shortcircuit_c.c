#include <stdint.h>
int main(void) {
    int64_t count = 0, i = 0;
    while (i < 10000000) {
        if (i > 10 && i < 1000 && i != 500) count++;
        if (i == 0 || i == 500000 || i == 9999999) count += 10;
        i++;
    }
    return (int)count;
}
