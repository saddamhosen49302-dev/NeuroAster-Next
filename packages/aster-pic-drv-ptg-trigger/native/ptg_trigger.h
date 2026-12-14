#ifndef ASTER_ASTER_PIC_DRV_PTG_TRIGGER_H
#define ASTER_ASTER_PIC_DRV_PTG_TRIGGER_H

#include <stdint.h>

#define PIC_ptg_trigger_ARCH_BITS 16
#define PIC_ptg_trigger_SFR_BASE  ((uint16_t)0x0FAC)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_ptg_trigger_gpio_t;

static inline void pic_ptg_trigger_set_output(pic_ptg_trigger_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_PTG_TRIGGER_H */