#ifndef ASTER_ASTER_PIC_DRV_OSC_PLL_H
#define ASTER_ASTER_PIC_DRV_OSC_PLL_H

#include <stdint.h>

#define PIC_osc_pll_ARCH_BITS 16
#define PIC_osc_pll_SFR_BASE  ((uint16_t)0x0FA8)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_osc_pll_gpio_t;

static inline void pic_osc_pll_set_output(pic_osc_pll_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_OSC_PLL_H */