#ifndef ASTER_ASTER_PIC_DRV_USB_FS_DEV_H
#define ASTER_ASTER_PIC_DRV_USB_FS_DEV_H

#include <stdint.h>

#define PIC_usb_fs_dev_ARCH_BITS 16
#define PIC_usb_fs_dev_SFR_BASE  ((uint16_t)0x0F9A)

typedef struct {
    volatile uint32_t tris;
    volatile uint32_t port;
    volatile uint32_t lat;
    volatile uint32_t ansel;
} pic_usb_fs_dev_gpio_t;

static inline void pic_usb_fs_dev_set_output(pic_usb_fs_dev_gpio_t *gpio, uint32_t mask) {
    if (gpio) { gpio->tris &= ~mask; }
}

#endif /* ASTER_ASTER_PIC_DRV_USB_FS_DEV_H */