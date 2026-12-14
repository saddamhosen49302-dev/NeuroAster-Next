#ifndef ASTER_ASTER_PIC_DRV_TMR5_H
#define ASTER_ASTER_PIC_DRV_TMR5_H

#include <stdint.h>

#define PIC_tmr5_ARCH_BITS 16
#define PIC_tmr5_SFR_BASE  ((uint16_t)0x0F68)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_tmr5_gpio_t;

static inline void pic_tmr5_set_output(pic_tmr5_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_TMR5_H */