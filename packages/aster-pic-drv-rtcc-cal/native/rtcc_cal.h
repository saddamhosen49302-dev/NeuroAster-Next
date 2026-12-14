#ifndef ASTER_ASTER_PIC_DRV_RTCC_CAL_H
#define ASTER_ASTER_PIC_DRV_RTCC_CAL_H

#include <stdint.h>

#define PIC_rtcc_cal_ARCH_BITS 16
#define PIC_rtcc_cal_SFR_BASE  ((uint16_t)0x0FA9)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_rtcc_cal_gpio_t;

static inline void pic_rtcc_cal_set_output(pic_rtcc_cal_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_RTCC_CAL_H */