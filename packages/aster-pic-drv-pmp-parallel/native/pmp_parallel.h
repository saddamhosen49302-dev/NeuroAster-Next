#ifndef ASTER_ASTER_PIC_DRV_PMP_PARALLEL_H
#define ASTER_ASTER_PIC_DRV_PMP_PARALLEL_H

#include <stdint.h>

#define PIC_pmp_parallel_ARCH_BITS 16
#define PIC_pmp_parallel_SFR_BASE  ((uint16_t)0x0FAA)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_pmp_parallel_gpio_t;

static inline void pic_pmp_parallel_set_output(pic_pmp_parallel_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_PMP_PARALLEL_H */