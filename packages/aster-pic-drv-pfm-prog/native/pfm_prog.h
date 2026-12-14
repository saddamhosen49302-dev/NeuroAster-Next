#ifndef ASTER_ASTER_PIC_DRV_PFM_PROG_H
#define ASTER_ASTER_PIC_DRV_PFM_PROG_H

#include <stdint.h>

#define PIC_pfm_prog_ARCH_BITS 16
#define PIC_pfm_prog_SFR_BASE  ((uint16_t)0x0FA5)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_pfm_prog_gpio_t;

static inline void pic_pfm_prog_set_output(pic_pfm_prog_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_PFM_PROG_H */