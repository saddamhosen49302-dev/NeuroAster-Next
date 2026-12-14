#ifndef ASTER_ASTER_PIC_DRV_GPIO_SLRCON_H
#define ASTER_ASTER_PIC_DRV_GPIO_SLRCON_H

#include <stdint.h>

#define PIC_gpio_slrcon_ARCH_BITS 16
#define PIC_gpio_slrcon_SFR_BASE  ((uint16_t)0x0F5F)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_gpio_slrcon_gpio_t;

static inline void pic_gpio_slrcon_set_output(pic_gpio_slrcon_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_GPIO_SLRCON_H */