#ifndef ASTER_ASTER_PIC_DRV_EBI_MEM_H
#define ASTER_ASTER_PIC_DRV_EBI_MEM_H

#include <stdint.h>

#define PIC_ebi_mem_ARCH_BITS 16
#define PIC_ebi_mem_SFR_BASE  ((uint16_t)0x0F9E)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_ebi_mem_gpio_t;

static inline void pic_ebi_mem_set_output(pic_ebi_mem_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_EBI_MEM_H */