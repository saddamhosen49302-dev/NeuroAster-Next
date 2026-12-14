#ifndef ASTER_ASTER_PIC16_PIC16F1503_H
#define ASTER_ASTER_PIC16_PIC16F1503_H

#include <stdint.h>

#define PIC_pic16f1503_ARCH_BITS 8
#define PIC_pic16f1503_SFR_BASE  ((uint16_t)0x0F16)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_pic16f1503_gpio_t;

static inline void pic_pic16f1503_set_output(pic_pic16f1503_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC16_PIC16F1503_H */