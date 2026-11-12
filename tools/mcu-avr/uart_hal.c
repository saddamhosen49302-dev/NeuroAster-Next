#include "avr.h"

int64_t hal_usart_init(int64_t id, int64_t baud, int64_t txp, int64_t txpin, int64_t rxp, int64_t rxpin) {
    (void)id; (void)txp; (void)txpin; (void)rxp; (void)rxpin;
    UBRR0H = 0;
    UBRR0L = (uint8_t)((16000000UL / (16UL * (unsigned long)baud)) - 1);
    UCSR0B = (uint8_t)((1u << TXEN0) | (1u << RXEN0));
    UCSR0C = (uint8_t)((1u << UCSZ01) | (1u << UCSZ00));
    return 0;
}

int64_t hal_usart_putc(int64_t id, int64_t c) {
    (void)id;
    while (!(UCSR0A & (1u << UDRE0))) { }
    UDR0 = (uint8_t)c;
    return 0;
}

int64_t hal_usart_getc(int64_t id) {
    (void)id;
    while (!(UCSR0A & (1u << RXC0))) { }
    return (int64_t)UDR0;
}

int64_t hal_usart_puts(int64_t id, const char* s) {
    while (*s) { hal_usart_putc(id, (int64_t)(unsigned char)*s); s++; }
    return 0;
}