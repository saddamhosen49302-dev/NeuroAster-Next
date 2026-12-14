#ifndef ASTER_ASTER_PIC_DRV_NVM_FLASH_H
#define ASTER_ASTER_PIC_DRV_NVM_FLASH_H

#include <stdint.h>

#define PIC_nvm_flash_ARCH_BITS 16
#define PIC_nvm_flash_SFR_BASE  ((uint16_t)0x0FA3)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_nvm_flash_gpio_t;

static inline void pic_nvm_flash_set_output(pic_nvm_flash_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_NVM_FLASH_H */