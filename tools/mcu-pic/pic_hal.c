#include "pic_hal.h"

void pic_gpio_init_out(uint8_t port, uint8_t pin) {
#if defined(__XC32) || defined(__mips__)
    (void)port;
    if (pin < 16u) {
        PIC32_TRISB &= ~(1u << pin);
    }
#elif defined(__XC8)
    if (port == 1u) { TRISB &= ~(1u << pin); }
    else if (port == 3u) { TRISD &= ~(1u << pin); }
#else
    if (port == 1u) { PIC_TRISB &= (uint8_t)~(1u << pin); }
    else if (port == 3u) { PIC_TRISD &= (uint8_t)~(1u << pin); }
#endif
}

void pic_gpio_write(uint8_t port, uint8_t pin, uint8_t val) {
#if defined(__XC32) || defined(__mips__)
    (void)port;
    if (pin < 16u) {
        if (val) PIC32_LATB |= (1u << pin);
        else     PIC32_LATB &= ~(1u << pin);
    }
#elif defined(__XC8)
    if (port == 1u) {
        if (val) PORTB |= (1u << pin); else PORTB &= ~(1u << pin);
    } else if (port == 3u) {
        if (val) PORTD |= (1u << pin); else PORTD &= ~(1u << pin);
    }
#else
    if (port == 1u) {
        if (val) PIC_PORTB |= (uint8_t)(1u << pin); else PIC_PORTB &= (uint8_t)~(1u << pin);
    } else if (port == 3u) {
        if (val) PIC_PORTD |= (uint8_t)(1u << pin); else PIC_PORTD &= (uint8_t)~(1u << pin);
    }
#endif
}