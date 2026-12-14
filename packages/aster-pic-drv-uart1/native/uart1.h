#ifndef ASTER_ASTER_PIC_DRV_UART1_H
#define ASTER_ASTER_PIC_DRV_UART1_H

#include <stdint.h>

#define PIC_uart1_ARCH_BITS 16
#define PIC_uart1_SFR_BASE  ((uint16_t)0x0F8D)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_uart1_gpio_t;

static inline void pic_uart1_set_output(pic_uart1_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_UART1_H */