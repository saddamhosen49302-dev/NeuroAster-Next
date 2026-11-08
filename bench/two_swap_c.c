#include <stdint.h>
int main(void) {
    int64_t a = 1, b = 2, i = 0;
    while (i < 5000000) {
        int64_t t = a;
        a = b;
        b = t;
        i++;
    }
    return (int)(a + b);
}
