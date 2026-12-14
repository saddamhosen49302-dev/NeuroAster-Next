#ifndef ASTER_ASTER_PIC_DRV_PWM4_H
#define ASTER_ASTER_PIC_DRV_PWM4_H

#include <stdint.h>

#define PIC_pwm4_ARCH_BITS 16
#define PIC_pwm4_SFR_BASE  ((uint16_t)0x0F74)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_pwm4_gpio_t;

static inline void pic_pwm4_set_output(pic_pwm4_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_PWM4_H */