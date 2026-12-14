#ifndef ASTER_ASTER_PIC24_PIC24FJ128GA057_H
#define ASTER_ASTER_PIC24_PIC24FJ128GA057_H

#include <stdint.h>

#define PIC_pic24fj128ga057_ARCH_BITS 16
#define PIC_pic24fj128ga057_SFR_BASE  ((uint16_t)0x0FCF)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_pic24fj128ga057_gpio_t;

static inline void pic_pic24fj128ga057_set_output(pic_pic24fj128ga057_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC24_PIC24FJ128GA057_H */