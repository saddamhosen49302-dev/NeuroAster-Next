#ifndef ASTER_ASTER_PIC_DRV_CLC1_H
#define ASTER_ASTER_PIC_DRV_CLC1_H

#include <stdint.h>

#define PIC_clc1_ARCH_BITS 16
#define PIC_clc1_SFR_BASE  ((uint16_t)0x0F7A)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_clc1_gpio_t;

static inline void pic_clc1_set_output(pic_clc1_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_CLC1_H */