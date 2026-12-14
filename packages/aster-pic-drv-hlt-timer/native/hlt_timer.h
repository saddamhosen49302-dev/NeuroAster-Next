#ifndef ASTER_ASTER_PIC_DRV_HLT_TIMER_H
#define ASTER_ASTER_PIC_DRV_HLT_TIMER_H

#include <stdint.h>

#define PIC_hlt_timer_ARCH_BITS 16
#define PIC_hlt_timer_SFR_BASE  ((uint16_t)0x0F6C)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_hlt_timer_gpio_t;

static inline void pic_hlt_timer_set_output(pic_hlt_timer_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_HLT_TIMER_H */