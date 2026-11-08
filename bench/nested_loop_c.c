#include <stdint.h>
int main(void) {
    int64_t sum = 0, i = 0;
    while (i < 1000) {
        int64_t j = 0;
        while (j < 1000) {
            sum += i + j;
            j++;
        }
        i++;
    }
    return (int)sum;
}
