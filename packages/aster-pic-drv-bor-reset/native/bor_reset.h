#ifndef ASTER_ASTER_PIC_DRV_BOR_RESET_H
#define ASTER_ASTER_PIC_DRV_BOR_RESET_H

#include <stdint.h>

#define PIC_bor_reset_ARCH_BITS 16
#define PIC_bor_reset_SFR_BASE  ((uint16_t)0x0FA7)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_bor_reset_gpio_t;

static inline void pic_bor_reset_set_output(pic_bor_reset_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_BOR_RESET_H */