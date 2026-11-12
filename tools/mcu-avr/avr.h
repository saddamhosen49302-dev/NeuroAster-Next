#ifndef AVR_H
#define AVR_H
#include <stdint.h>

#define REG8(addr)  (*(volatile uint8_t*)(addr))
#define REG16(addr) (*(volatile uint16_t*)(addr))

/* ATmega328P memory-mapped I/O (0x20-0xFF region) */

/* GPIO: B, C, D */
#define PINB    REG8(0x23)
#define DDRB    REG8(0x24)
#define PORTB   REG8(0x25)
#define PINC    REG8(0x26)
#define DDRC    REG8(0x27)
#define PORTC   REG8(0x28)
#define PIND    REG8(0x29)
#define DDRD    REG8(0x2A)
#define PORTD   REG8(0x2B)

/* USART0 */
#define UCSR0A  REG8(0xC0)
#define UCSR0B  REG8(0xC1)
#define UCSR0C  REG8(0xC2)
#define UBRR0L  REG8(0xC4)
#define UBRR0H  REG8(0xC5)
#define UDR0    REG8(0xC6)

/* SPI */
#define SPCR    REG8(0x4C)
#define SPSR    REG8(0x4D)
#define SPDR    REG8(0x4E)

/* ADC */
#define ADCL    REG8(0x78)
#define ADCH    REG8(0x79)
#define ADCSRA  REG8(0x7A)
#define ADMUX   REG8(0x7C)

/* Timer1 (16-bit) */
#define TCCR1A  REG8(0x80)
#define TCCR1B  REG8(0x81)
#define TCNT1L  REG8(0x84)
#define TCNT1H  REG8(0x85)
#define ICR1L   REG8(0x86)
#define ICR1H   REG8(0x87)
#define OCR1AL  REG8(0x88)
#define OCR1AH  REG8(0x89)

/* Bit definitions */
#define TXEN0   3
#define RXEN0   4
#define UDRE0   5
#define RXC0    7
#define UCSZ00  1
#define UCSZ01  2
#define SPE     6
#define MSTR    4
#define SPIF    7
#define ADEN    7
#define ADSC    6
#define ADPS0   0
#define ADPS1   1
#define ADPS2   2
#define REFS0   6
#define WGM11   1
#define WGM12   3
#define WGM13   4
#define COM1A1  7

#endif