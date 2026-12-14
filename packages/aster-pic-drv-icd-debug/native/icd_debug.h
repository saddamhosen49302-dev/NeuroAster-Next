#ifndef ASTER_ASTER_PIC_DRV_ICD_DEBUG_H
#define ASTER_ASTER_PIC_DRV_ICD_DEBUG_H

#include <stdint.h>

#define PIC_icd_debug_ARCH_BITS 16
#define PIC_icd_debug_SFR_BASE  ((uint16_t)0x0FB2)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_icd_debug_gpio_t;

static inline void pic_icd_debug_set_output(pic_icd_debug_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_ICD_DEBUG_H */