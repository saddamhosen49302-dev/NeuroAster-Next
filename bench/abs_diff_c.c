#include <stdint.h>
int main(void) {
    int64_t sum = 0, i = 0;
    while (i < 10000000) {
        int64_t a = i, b = 5000000;
        int64_t diff = (a > b) ? (a - b) : (b - a);
        sum += diff;
        i++;
    }
    return (int)sum;
}
