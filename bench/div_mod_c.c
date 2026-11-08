#include <stdint.h>
int main(void) {
    int64_t sum = 0, i = 1;
    while (i < 5000000) {
        sum += i / 7;
        sum += i % 7;
        i++;
    }
    return (int)sum;
}
