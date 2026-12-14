#ifndef ASTER_ASTER_PIC24_PIC24FJ128GA026_H
#define ASTER_ASTER_PIC24_PIC24FJ128GA026_H

#include <stdint.h>

#define PIC_pic24fj128ga026_ARCH_BITS 16
#define PIC_pic24fj128ga026_SFR_BASE  ((uint16_t)0x0F91)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_pic24fj128ga026_gpio_t;

static inline void pic_pic24fj128ga026_set_output(pic_pic24fj128ga026_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC24_PIC24FJ128GA026_H */