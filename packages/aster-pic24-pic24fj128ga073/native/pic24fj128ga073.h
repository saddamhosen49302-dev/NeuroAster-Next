#ifndef ASTER_ASTER_PIC24_PIC24FJ128GA073_H
#define ASTER_ASTER_PIC24_PIC24FJ128GA073_H

#include <stdint.h>

#define PIC_pic24fj128ga073_ARCH_BITS 16
#define PIC_pic24fj128ga073_SFR_BASE  ((uint16_t)0x0FEF)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_pic24fj128ga073_gpio_t;

static inline void pic_pic24fj128ga073_set_output(pic_pic24fj128ga073_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC24_PIC24FJ128GA073_H */