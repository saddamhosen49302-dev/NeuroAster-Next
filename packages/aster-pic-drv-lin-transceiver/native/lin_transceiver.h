#ifndef ASTER_ASTER_PIC_DRV_LIN_TRANSCEIVER_H
#define ASTER_ASTER_PIC_DRV_LIN_TRANSCEIVER_H

#include <stdint.h>

#define PIC_lin_transceiver_ARCH_BITS 16
#define PIC_lin_transceiver_SFR_BASE  ((uint16_t)0x0F99)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_lin_transceiver_gpio_t;

static inline void pic_lin_transceiver_set_output(pic_lin_transceiver_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_LIN_TRANSCEIVER_H */