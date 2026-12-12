#ifndef ASTER_MATH_H
#define ASTER_MATH_H
#include <stdint.h>

/* Embedded exp() polyfill ? 1e-5 relative error, no libm dependency. */
static inline float aster_exp(float x) {
    if (x < -87.0f) return 0.0f;
    if (x >  88.0f) return 3.4e38f;
    float y = x * 1.44269504f;
    int i = (int)(y + (y >= 0.0f ? 0.5f : -0.5f));
    float f = x - (float)i * 0.69314718f;
    float fe = 1.0f + f*(1.0f + f*(0.5f + f*(0.16666667f + f*(0.04166667f + f*0.0083333f))));
    union { float f; int32_t i; } u;
    u.i = (127 + i) << 23;
    return fe * u.f;
}
#define exp(x) aster_exp((float)(x))
#endif
