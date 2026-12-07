#ifndef ASTER_AVR_HAL_H
#define ASTER_AVR_HAL_H

#include <stdint.h>

/* ATmega328P (Arduino Uno / Nano) Direct I/O Registers */
#define AVR_DDRB  (*(volatile uint8_t *)0x24u)
#define AVR_PORTB (*(volatile uint8_t *)0x25u)
#define AVR_DDRC  (*(volatile uint8_t *)0x27u)
#define AVR_PORTC (*(volatile uint8_t *)0x28u)
#define AVR_DDRD  (*(volatile uint8_t *)0x2Au)
#define AVR_PORTD (*(volatile uint8_t *)0x2Bu)

static inline void avr_pin_mode_out(int64_t arduino_pin) {
    if (arduino_pin >= 0 && arduino_pin <= 7) {
        AVR_DDRD |= (uint8_t)(1u << (uint8_t)arduino_pin);
    } else if (arduino_pin >= 8 && arduino_pin <= 13) {
        AVR_DDRB |= (uint8_t)(1u << (uint8_t)(arduino_pin - 8));
    }
}

static inline void avr_digital_write(int64_t arduino_pin, int64_t val) {
    if (arduino_pin >= 0 && arduino_pin <= 7) {
        if (val) AVR_PORTD |= (uint8_t)(1u << (uint8_t)arduino_pin);
        else     AVR_PORTD &= (uint8_t)~(1u << (uint8_t)arduino_pin);
    } else if (arduino_pin >= 8 && arduino_pin <= 13) {
        if (val) AVR_PORTB |= (uint8_t)(1u << (uint8_t)(arduino_pin - 8));
        else     AVR_PORTB &= (uint8_t)~(1u << (uint8_t)(arduino_pin - 8));
    }
}

#endif /* ASTER_AVR_HAL_H */