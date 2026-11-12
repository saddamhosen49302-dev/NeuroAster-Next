#include "avr.h"

int64_t hal_gpio_init(int64_t port, int64_t pin) {
    int p = (int)port, b = (int)pin;
    if (p == 0) { DDRB |= (uint8_t)(1u << b); return 0; }
    if (p == 1) { DDRC |= (uint8_t)(1u << b); return 0; }
    if (p == 2) { DDRD |= (uint8_t)(1u << b); return 0; }
    return -1;
}

int64_t hal_gpio_set(int64_t port, int64_t pin) {
    int p = (int)port, b = (int)pin;
    if (p == 0) { PORTB |= (uint8_t)(1u << b); return 0; }
    if (p == 1) { PORTC |= (uint8_t)(1u << b); return 0; }
    if (p == 2) { PORTD |= (uint8_t)(1u << b); return 0; }
    return -1;
}

int64_t hal_gpio_clear(int64_t port, int64_t pin) {
    int p = (int)port, b = (int)pin;
    if (p == 0) { PORTB &= (uint8_t)~(1u << b); return 0; }
    if (p == 1) { PORTC &= (uint8_t)~(1u << b); return 0; }
    if (p == 2) { PORTD &= (uint8_t)~(1u << b); return 0; }
    return -1;
}

int64_t hal_gpio_toggle(int64_t port, int64_t pin) {
    int p = (int)port, b = (int)pin;
    if (p == 0) { PORTB ^= (uint8_t)(1u << b); return 0; }
    if (p == 1) { PORTC ^= (uint8_t)(1u << b); return 0; }
    if (p == 2) { PORTD ^= (uint8_t)(1u << b); return 0; }
    return -1;
}

int64_t hal_delay_ms(int64_t ms) {
    while (ms-- > 0) {
        for (volatile uint16_t i = 0; i < 1600; i++) { }
    }
    return 0;
}