#ifndef ASTER_ASTER_PIC_DRV_ETH_MAC_H
#define ASTER_ASTER_PIC_DRV_ETH_MAC_H

#include <stdint.h>

#define PIC_eth_mac_ARCH_BITS 16
#define PIC_eth_mac_SFR_BASE  ((uint16_t)0x0F9C)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_eth_mac_gpio_t;

static inline void pic_eth_mac_set_output(pic_eth_mac_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_ETH_MAC_H */