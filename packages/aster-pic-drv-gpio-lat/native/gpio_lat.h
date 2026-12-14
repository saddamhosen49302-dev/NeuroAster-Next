#ifndef ASTER_ASTER_PIC_DRV_GPIO_LAT_H
#define ASTER_ASTER_PIC_DRV_GPIO_LAT_H

#include <stdint.h>

#define PIC_gpio_lat_ARCH_BITS 16
#define PIC_gpio_lat_SFR_BASE  ((uint16_t)0x0F5A)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_gpio_lat_gpio_t;

static inline void pic_gpio_lat_set_output(pic_gpio_lat_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_GPIO_LAT_H */