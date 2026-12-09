#include "aster_hal.h"
#include <avr/io.h>
#include <util/delay.h>
void aster_gpio_mode(int64_t pin, int64_t mode) { uint8_t p = (uint8_t)pin; if (p < 8) { if (mode == 1) DDRB |= (uint8_t)(1U << p); else DDRB &= (uint8_t)~(1U << p); } }
void aster_gpio_write(int64_t pin, bool high) { uint8_t p = (uint8_t)pin; if (p < 8) { if (high) PORTB |= (uint8_t)(1U << p); else PORTB &= (uint8_t)~(1U << p); } }
bool aster_gpio_read(int64_t pin) { uint8_t p = (uint8_t)pin; if (p < 8) return (PINB & (uint8_t)(1U << p)) != 0; return false; }
void aster_uart_init(int64_t baud) { uint32_t b = (uint32_t)baud; uint16_t ubrr = (uint16_t)((F_CPU / 16UL / b) - 1UL); UBRR0H = (uint8_t)(ubrr >> 8); UBRR0L = (uint8_t)ubrr; UCSR0B = (1 << TXEN0) | (1 << RXEN0); UCSR0C = (1 << UCSZ01) | (1 << UCSZ00); }
void aster_uart_write_byte(int64_t data) { while (!(UCSR0A & (1 << UDRE0))) {} UDR0 = (uint8_t)data; }
int64_t aster_uart_read_byte(void) { while (!(UCSR0A & (1 << RXC0))) {} return (int64_t)UDR0; }
void aster_pwm_init(int64_t channel) { (void)channel; DDRB |= (1 << DDB6); TCCR0A = (1 << COM0A1) | (1 << WGM01) | (1 << WGM00); TCCR0B = (1 << CS01); OCR0A = 0; }
void aster_pwm_set_duty(int64_t channel, int64_t duty) { (void)channel; OCR0A = (uint8_t)duty; }
int64_t aster_adc_read(int64_t channel) { ADMUX = (uint8_t)((1 << REFS0) | ((uint8_t)channel & 0x07U)); ADCSRA = (1 << ADEN) | (1 << ADPS2) | (1 << ADPS1) | (1 << ADPS0) | (1 << ADSC); while (ADCSRA & (1 << ADSC)) {} return (int64_t)ADC; }
void aster_delay_ms(int64_t ms) { while (ms-- > 0) { _delay_ms(1); } }
void aster_spi_init(void) { DDRB |= (1 << DDB2) | (1 << DDB3) | (1 << DDB5); SPCR = (1 << SPE) | (1 << MSTR) | (1 << SPR0); }
int64_t aster_spi_transfer(int64_t data) { SPDR = (uint8_t)data; while (!(SPSR & (1 << SPIF))) {} return (int64_t)SPDR; }
void aster_i2c_init(int64_t freq_hz) { uint32_t f = (uint32_t)freq_hz; TWSR = 0; TWBR = (uint8_t)(((F_CPU / f) - 16UL) / 2UL); TWCR = (1 << TWEN); }
bool aster_i2c_write_reg(int64_t addr, int64_t reg_addr, int64_t data) { TWCR = (1 << TWINT) | (1 << TWSTA) | (1 << TWEN); while (!(TWCR & (1 << TWINT))) {} TWDR = (uint8_t)(((uint8_t)addr << 1) & 0xFEU); TWCR = (1 << TWINT) | (1 << TWEN); while (!(TWCR & (1 << TWINT))) {} if ((TWSR & 0xF8U) != 0x18U) { TWCR = (1 << TWINT) | (1 << TWSTO) | (1 << TWEN); return false; } TWDR = (uint8_t)reg_addr; TWCR = (1 << TWINT) | (1 << TWEN); while (!(TWCR & (1 << TWINT))) {} TWDR = (uint8_t)data; TWCR = (1 << TWINT) | (1 << TWEN); while (!(TWCR & (1 << TWINT))) {} TWCR = (1 << TWINT) | (1 << TWSTO) | (1 << TWEN); return true; }
int64_t aster_i2c_read_reg(int64_t addr, int64_t reg_addr) { TWCR = (1 << TWINT) | (1 << TWSTA) | (1 << TWEN); while (!(TWCR & (1 << TWINT))) {} TWDR = (uint8_t)(((uint8_t)addr << 1) & 0xFEU); TWCR = (1 << TWINT) | (1 << TWEN); while (!(TWCR & (1 << TWINT))) {} if ((TWSR & 0xF8U) != 0x18U) { TWCR = (1 << TWINT) | (1 << TWSTO) | (1 << TWEN); return -1; } TWDR = (uint8_t)reg_addr; TWCR = (1 << TWINT) | (1 << TWEN); while (!(TWCR & (1 << TWINT))) {} TWCR = (1 << TWINT) | (1 << TWSTA) | (1 << TWEN); while (!(TWCR & (1 << TWINT))) {} TWDR = (uint8_t)(((uint8_t)addr << 1) | 0x01U); TWCR = (1 << TWINT) | (1 << TWEN); while (!(TWCR & (1 << TWINT))) {} if ((TWSR & 0xF8U) != 0x40U) { TWCR = (1 << TWINT) | (1 << TWSTO) | (1 << TWEN); return -1; } TWCR = (1 << TWINT) | (1 << TWEN); while (!(TWCR & (1 << TWINT))) {} uint8_t val = TWDR; TWCR = (1 << TWINT) | (1 << TWSTO) | (1 << TWEN); return (int64_t)val; }
