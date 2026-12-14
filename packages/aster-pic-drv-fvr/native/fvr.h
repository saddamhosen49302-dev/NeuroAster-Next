#ifndef ASTER_ASTER_PIC_DRV_FVR_H
#define ASTER_ASTER_PIC_DRV_FVR_H

#include <stdint.h>

#define PIC_fvr_ARCH_BITS 16
#define PIC_fvr_SFR_BASE  ((uint16_t)0x0F88)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_fvr_gpio_t;

static inline void pic_fvr_set_output(pic_fvr_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_FVR_H */