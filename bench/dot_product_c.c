#include <stdint.h>
int main(void) {
    int64_t sum = 0, i = 0;
    while (i < 5000000) {
        int64_t a = i, b = i + 1;
        sum += a * b;
        i++;
    }
    return (int)sum;
}
