#ifndef ASTER_ASTER_PIC_DRV_CRC_SCAN_H
#define ASTER_ASTER_PIC_DRV_CRC_SCAN_H

#include <stdint.h>

#define PIC_crc_scan_ARCH_BITS 16
#define PIC_crc_scan_SFR_BASE  ((uint16_t)0x0F80)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_crc_scan_gpio_t;

static inline void pic_crc_scan_set_output(pic_crc_scan_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_CRC_SCAN_H */