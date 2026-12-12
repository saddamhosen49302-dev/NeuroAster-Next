/* NeuroAster embedded math stubs ? libm-free exp() for RP2040.
 * Auto-compiled by Pico arm's mcu_dir/*.c loop in main.rs. */
#include <stdint.h>

double exp(double x) {
    if (x < -700.0) return 0.0;
    if (x >  700.0) return 1e308;
    double y = x * 1.4426950408889634;
    int64_t i = (int64_t)(y + (y >= 0.0 ? 0.5 : -0.5));
    double f = x - (double)i * 0.6931471805599453;
    double fe = 1.0 + f*(1.0 + f*(0.5 + f*(0.16666666666666666
                + f*(0.041666666666666664 + f*0.008333333333333333))));
    union { double d; int64_t i; } u;
    u.i = ((int64_t)(1023 + i)) << 52;
    return fe * u.d;
}

float expf(float x) { return (float)exp((double)x); }
