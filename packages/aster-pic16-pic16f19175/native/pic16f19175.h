#ifndef ASTER_ASTER_PIC16_PIC16F19175_H
#define ASTER_ASTER_PIC16_PIC16F19175_H

#include <stdint.h>

#define PIC_pic16f19175_ARCH_BITS 8
#define PIC_pic16f19175_SFR_BASE  ((uint16_t)0x0F60)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_pic16f19175_gpio_t;

static inline void pic_pic16f19175_set_output(pic_pic16f19175_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC16_PIC16F19175_H */