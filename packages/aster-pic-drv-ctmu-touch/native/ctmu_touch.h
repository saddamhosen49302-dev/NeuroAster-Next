#ifndef ASTER_ASTER_PIC_DRV_CTMU_TOUCH_H
#define ASTER_ASTER_PIC_DRV_CTMU_TOUCH_H

#include <stdint.h>

#define PIC_ctmu_touch_ARCH_BITS 16
#define PIC_ctmu_touch_SFR_BASE  ((uint16_t)0x0FAF)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_ctmu_touch_gpio_t;

static inline void pic_ctmu_touch_set_output(pic_ctmu_touch_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_CTMU_TOUCH_H */