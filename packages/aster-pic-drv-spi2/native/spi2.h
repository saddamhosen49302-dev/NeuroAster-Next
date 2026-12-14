#ifndef ASTER_ASTER_PIC_DRV_SPI2_H
#define ASTER_ASTER_PIC_DRV_SPI2_H

#include <stdint.h>

#define PIC_spi2_ARCH_BITS 16
#define PIC_spi2_SFR_BASE  ((uint16_t)0x0F91)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_spi2_gpio_t;

static inline void pic_spi2_set_output(pic_spi2_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_SPI2_H */