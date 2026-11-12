#include <stdint.h>
int main(void) {
    int64_t a[1000];
    for (int64_t i = 0; i < 1000; i++) a[i] = (i * 7919) % 1000;
    for (int64_t i = 0; i < 1000; i++) {
        for (int64_t j = 0; j < 999 - i; j++) {
            if (a[j] > a[j + 1]) {
                int64_t tmp = a[j]; a[j] = a[j + 1]; a[j + 1] = tmp;
            }
        }
    }
    return (int)a[500];
}