#ifndef ASTER_ASTER_PIC18_PIC18LF46K80_H
#define ASTER_ASTER_PIC18_PIC18LF46K80_H

#include <stdint.h>

#define PIC_pic18lf46k80_ARCH_BITS 8
#define PIC_pic18lf46k80_SFR_BASE  ((uint16_t)0x0F44)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_pic18lf46k80_gpio_t;

static inline void pic_pic18lf46k80_set_output(pic_pic18lf46k80_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC18_PIC18LF46K80_H */