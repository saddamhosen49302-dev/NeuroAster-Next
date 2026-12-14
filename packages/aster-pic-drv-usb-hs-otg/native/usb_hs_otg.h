#ifndef ASTER_ASTER_PIC_DRV_USB_HS_OTG_H
#define ASTER_ASTER_PIC_DRV_USB_HS_OTG_H

#include <stdint.h>

#define PIC_usb_hs_otg_ARCH_BITS 16
#define PIC_usb_hs_otg_SFR_BASE  ((uint16_t)0x0F9B)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_usb_hs_otg_gpio_t;

static inline void pic_usb_hs_otg_set_output(pic_usb_hs_otg_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_USB_HS_OTG_H */