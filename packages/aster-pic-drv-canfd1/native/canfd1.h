#ifndef ASTER_ASTER_PIC_DRV_CANFD1_H
#define ASTER_ASTER_PIC_DRV_CANFD1_H

#include <stdint.h>

#define PIC_canfd1_ARCH_BITS 16
#define PIC_canfd1_SFR_BASE  ((uint16_t)0x0F98)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_canfd1_gpio_t;

static inline void pic_canfd1_set_output(pic_canfd1_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_CANFD1_H */