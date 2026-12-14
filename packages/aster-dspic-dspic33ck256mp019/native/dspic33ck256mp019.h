#ifndef ASTER_ASTER_DSPIC_DSPIC33CK256MP019_H
#define ASTER_ASTER_DSPIC_DSPIC33CK256MP019_H

#include <stdint.h>

#define PIC_dspic33ck256mp019_ARCH_BITS 16
#define PIC_dspic33ck256mp019_SFR_BASE  ((uint16_t)0x0F84)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_dspic33ck256mp019_gpio_t;

static inline void pic_dspic33ck256mp019_set_output(pic_dspic33ck256mp019_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_DSPIC_DSPIC33CK256MP019_H */