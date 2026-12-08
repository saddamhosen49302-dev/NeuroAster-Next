#include "aster_hal.h"
#include <avr/io.h>
void aster_gpio_mode(aster_pin_t pin, aster_pin_mode_t mode) { if (pin < 8) { if (mode == ASTER_PIN_OUTPUT) DDRB |= (uint8_t)(1U << pin); else DDRB &= (uint8_t)~(1U << pin); } }
void aster_gpio_write(aster_pin_t pin, bool high) { if (pin < 8) { if (high) PORTB |= (uint8_t)(1U << pin); else PORTB &= (uint8_t)~(1U << pin); } }
bool aster_gpio_read(aster_pin_t pin) { if (pin < 8) return (PINB & (uint8_t)(1U << pin)) != 0; return false; }
void aster_uart_init(uint32_t baud) { uint16_t ubrr = (uint16_t)((F_CPU / 16UL / baud) - 1UL); UBRR0H = (uint8_t)(ubrr >> 8); UBRR0L = (uint8_t)ubrr; UCSR0B = (1 << TXEN0); UCSR0C = (1 << UCSZ01) | (1 << UCSZ00); }
void aster_uart_write_byte(uint8_t data) { while (!(UCSR0A & (1 << UDRE0))) {} UDR0 = data; }
void aster_pwm_init(uint8_t channel) { (void)channel; DDRB |= (1 << DDB6); TCCR0A = (1 << COM0A1) | (1 << WGM01) | (1 << WGM00); TCCR0B = (1 << CS01); OCR0A = 0; }
void aster_pwm_set_duty(uint8_t channel, uint8_t duty) { (void)channel; OCR0A = duty; }
