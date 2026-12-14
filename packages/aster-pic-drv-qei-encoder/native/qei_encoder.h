#ifndef ASTER_ASTER_PIC_DRV_QEI_ENCODER_H
#define ASTER_ASTER_PIC_DRV_QEI_ENCODER_H

#include <stdint.h>

#define PIC_qei_encoder_ARCH_BITS 16
#define PIC_qei_encoder_SFR_BASE  ((uint16_t)0x0FAB)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_qei_encoder_gpio_t;

static inline void pic_qei_encoder_set_output(pic_qei_encoder_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_QEI_ENCODER_H */