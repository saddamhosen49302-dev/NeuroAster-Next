#ifndef ASTER_ASTER_PIC_DRV_CLC4_H
#define ASTER_ASTER_PIC_DRV_CLC4_H

#include <stdint.h>

#define PIC_clc4_ARCH_BITS 16
#define PIC_clc4_SFR_BASE  ((uint16_t)0x0F7D)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_clc4_gpio_t;

static inline void pic_clc4_set_output(pic_clc4_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_CLC4_H */