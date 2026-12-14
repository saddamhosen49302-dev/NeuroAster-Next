#ifndef ASTER_ASTER_PIC18_PIC18F4455_H
#define ASTER_ASTER_PIC18_PIC18F4455_H

#include <stdint.h>

#define PIC_pic18f4455_ARCH_BITS 8
#define PIC_pic18f4455_SFR_BASE  ((uint16_t)0x0FBA)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_pic18f4455_gpio_t;

static inline void pic_pic18f4455_set_output(pic_pic18f4455_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC18_PIC18F4455_H */