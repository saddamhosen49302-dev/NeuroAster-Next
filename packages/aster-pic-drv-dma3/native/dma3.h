#ifndef ASTER_ASTER_PIC_DRV_DMA3_H
#define ASTER_ASTER_PIC_DRV_DMA3_H

#include <stdint.h>

#define PIC_dma3_ARCH_BITS 16
#define PIC_dma3_SFR_BASE  ((uint16_t)0x0FA1)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_dma3_gpio_t;

static inline void pic_dma3_set_output(pic_dma3_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_DMA3_H */