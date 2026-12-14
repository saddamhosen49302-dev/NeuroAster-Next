#ifndef ASTER_ASTER_PIC18_PIC18LF57K42_H
#define ASTER_ASTER_PIC18_PIC18LF57K42_H

#include <stdint.h>

#define PIC_pic18lf57k42_ARCH_BITS 8
#define PIC_pic18lf57k42_SFR_BASE  ((uint16_t)0x0F55)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_pic18lf57k42_gpio_t;

static inline void pic_pic18lf57k42_set_output(pic_pic18lf57k42_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC18_PIC18LF57K42_H */