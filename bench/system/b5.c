#include <stdint.h>
int main(void) {
    static float a[16384], b[16384], c[16384];
    for (int64_t i = 0; i < 16384; i++) {
        a[i] = (i % 10) * 0.1f;
        b[i] = ((i * 3) % 10) * 0.1f;
    }
    for (int64_t i = 0; i < 128; i++) {
        for (int64_t j = 0; j < 128; j++) {
            float sum = 0;
            for (int64_t k = 0; k < 128; k++) sum += a[i*128+k] * b[k*128+j];
            c[i*128+j] = sum;
        }
    }
    return ((int)(c[8192] * 100.0f)) % 256;
}