#ifndef ASTER_ASTER_PIC_DRV_GPIO_PPS_IN_H
#define ASTER_ASTER_PIC_DRV_GPIO_PPS_IN_H

#include <stdint.h>

#define PIC_gpio_pps_in_ARCH_BITS 16
#define PIC_gpio_pps_in_SFR_BASE  ((uint16_t)0x0F61)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_gpio_pps_in_gpio_t;

static inline void pic_gpio_pps_in_set_output(pic_gpio_pps_in_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_GPIO_PPS_IN_H */