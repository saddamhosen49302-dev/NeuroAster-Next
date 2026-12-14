#ifndef ASTER_ASTER_PIC_DRV_WDT_WWDT_H
#define ASTER_ASTER_PIC_DRV_WDT_WWDT_H

#include <stdint.h>

#define PIC_wdt_wwdt_ARCH_BITS 16
#define PIC_wdt_wwdt_SFR_BASE  ((uint16_t)0x0FA6)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_wdt_wwdt_gpio_t;

static inline void pic_wdt_wwdt_set_output(pic_wdt_wwdt_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_WDT_WWDT_H */