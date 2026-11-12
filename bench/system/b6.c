#include <stdlib.h>
#include <stdint.h>
int main(void) {
    for (int64_t i = 0; i < 10000; i++) {
        int64_t* p = (int64_t*)malloc(24);
        p[0] = i; p[1] = 0; p[2] = 0;
    }
    return 10000 % 256;
}