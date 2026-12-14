#ifndef ASTER_ASTER_PIC_DRV_CRYPTO_AES_H
#define ASTER_ASTER_PIC_DRV_CRYPTO_AES_H

#include <stdint.h>

#define PIC_crypto_aes_ARCH_BITS 16
#define PIC_crypto_aes_SFR_BASE  ((uint16_t)0x0FB0)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_crypto_aes_gpio_t;

static inline void pic_crypto_aes_set_output(pic_crypto_aes_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_CRYPTO_AES_H */