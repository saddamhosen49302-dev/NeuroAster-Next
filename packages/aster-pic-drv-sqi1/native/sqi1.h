#ifndef ASTER_ASTER_PIC_DRV_SQI1_H
#define ASTER_ASTER_PIC_DRV_SQI1_H

#include <stdint.h>

#define PIC_sqi1_ARCH_BITS 16
#define PIC_sqi1_SFR_BASE  ((uint16_t)0x0F9D)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_sqi1_gpio_t;

static inline void pic_sqi1_set_output(pic_sqi1_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_SQI1_H */