#ifndef ASTER_ASTER_PIC32_PIC32MZ2048EFH_045_H
#define ASTER_ASTER_PIC32_PIC32MZ2048EFH_045_H

#include <stdint.h>

#define PIC_pic32mz2048efh_045_ARCH_BITS 32
#define PIC_pic32mz2048efh_045_SFR_BASE  ((uint16_t)0x0F4E)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_pic32mz2048efh_045_gpio_t;

static inline void pic_pic32mz2048efh_045_set_output(pic_pic32mz2048efh_045_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC32_PIC32MZ2048EFH_045_H */