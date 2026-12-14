#ifndef ASTER_ASTER_PIC_DRV_EEPROM_DATA_H
#define ASTER_ASTER_PIC_DRV_EEPROM_DATA_H

#include <stdint.h>

#define PIC_eeprom_data_ARCH_BITS 16
#define PIC_eeprom_data_SFR_BASE  ((uint16_t)0x0FA4)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_eeprom_data_gpio_t;

static inline void pic_eeprom_data_set_output(pic_eeprom_data_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_EEPROM_DATA_H */