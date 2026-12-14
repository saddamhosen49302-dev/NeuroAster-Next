#ifndef ASTER_ASTER_PIC16_PIC16LF18456_H
#define ASTER_ASTER_PIC16_PIC16LF18456_H

#include <stdint.h>

#define PIC_pic16lf18456_ARCH_BITS 8
#define PIC_pic16lf18456_SFR_BASE  ((uint16_t)0x0F7D)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_pic16lf18456_gpio_t;

static inline void pic_pic16lf18456_set_output(pic_pic16lf18456_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC16_PIC16LF18456_H */