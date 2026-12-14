#ifndef ASTER_ASTER_PIC_DRV_EUSART1_H
#define ASTER_ASTER_PIC_DRV_EUSART1_H

#include <stdint.h>

#define PIC_eusart1_ARCH_BITS 16
#define PIC_eusart1_SFR_BASE  ((uint16_t)0x0F8B)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_eusart1_gpio_t;

static inline void pic_eusart1_set_output(pic_eusart1_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_EUSART1_H */