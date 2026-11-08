#include <stdint.h>
int64_t int_show(int64_t self) { return self; }
int main(void) {
    int64_t sum = 0, i = 0;
    while (i < 5000000) { sum += int_show(i); i++; }
    return (int)sum;
}
