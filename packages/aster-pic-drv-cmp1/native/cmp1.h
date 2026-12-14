#ifndef ASTER_ASTER_PIC_DRV_CMP1_H
#define ASTER_ASTER_PIC_DRV_CMP1_H

#include <stdint.h>

#define PIC_cmp1_ARCH_BITS 16
#define PIC_cmp1_SFR_BASE  ((uint16_t)0x0F86)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_cmp1_gpio_t;

static inline void pic_cmp1_set_output(pic_cmp1_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_CMP1_H */