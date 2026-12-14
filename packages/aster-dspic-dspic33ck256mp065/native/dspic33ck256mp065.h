#ifndef ASTER_ASTER_DSPIC_DSPIC33CK256MP065_H
#define ASTER_ASTER_DSPIC_DSPIC33CK256MP065_H

#include <stdint.h>

#define PIC_dspic33ck256mp065_ARCH_BITS 16
#define PIC_dspic33ck256mp065_SFR_BASE  ((uint16_t)0x0FE0)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_dspic33ck256mp065_gpio_t;

static inline void pic_dspic33ck256mp065_set_output(pic_dspic33ck256mp065_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_DSPIC_DSPIC33CK256MP065_H */