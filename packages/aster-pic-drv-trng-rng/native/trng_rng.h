#ifndef ASTER_ASTER_PIC_DRV_TRNG_RNG_H
#define ASTER_ASTER_PIC_DRV_TRNG_RNG_H

#include <stdint.h>

#define PIC_trng_rng_ARCH_BITS 16
#define PIC_trng_rng_SFR_BASE  ((uint16_t)0x0FB1)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_trng_rng_gpio_t;

static inline void pic_trng_rng_set_output(pic_trng_rng_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_TRNG_RNG_H */