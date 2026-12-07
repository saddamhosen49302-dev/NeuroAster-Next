#include <stdint.h>

#define SIO_BASE          0xD0000000u
#define SIO_GPIO_OUT_SET  (*(volatile uint32_t *)(SIO_BASE + 0x014u))
#define SIO_GPIO_OUT_CLR  (*(volatile uint32_t *)(SIO_BASE + 0x018u))
#define SIO_GPIO_OE_SET   (*(volatile uint32_t *)(SIO_BASE + 0x024u))

void pico_gpio_init_out(uint32_t pin) {
    if (pin < 30u) {
        SIO_GPIO_OE_SET = (1u << pin);
    }
}

void pico_gpio_write(uint32_t pin, uint32_t val) {
    if (pin < 30u) {
        if (val) {
            SIO_GPIO_OUT_SET = (1u << pin);
        } else {
            SIO_GPIO_OUT_CLR = (1u << pin);
        }
    }
}