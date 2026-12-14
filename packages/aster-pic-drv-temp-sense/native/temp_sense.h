#ifndef ASTER_ASTER_PIC_DRV_TEMP_SENSE_H
#define ASTER_ASTER_PIC_DRV_TEMP_SENSE_H

#include <stdint.h>

#define PIC_temp_sense_ARCH_BITS 16
#define PIC_temp_sense_SFR_BASE  ((uint16_t)0x0F89)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_temp_sense_gpio_t;

static inline void pic_temp_sense_set_output(pic_temp_sense_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_TEMP_SENSE_H */