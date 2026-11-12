#include "avr.h"

int64_t hal_spi_init(int64_t id, int64_t prescaler, int64_t sckp, int64_t sckpin,
                     int64_t mosip, int64_t mosipin, int64_t misop, int64_t misopin) {
    (void)id; (void)sckp; (void)sckpin; (void)mosip; (void)mosipin; (void)misop; (void)misopin;
    DDRB |= (1u << 5);   /* SCK */
    DDRB |= (1u << 3);   /* MOSI */
    DDRB |= (1u << 2);   /* SS */
    DDRB &= (uint8_t)~(1u << 4);  /* MISO input */
    SPCR = (uint8_t)((1u << SPE) | (1u << MSTR) | (prescaler & 0x3));
    SPSR = (uint8_t)(((prescaler >> 2) & 0x1) << 0);
    return 0;
}

int64_t hal_spi_transfer(int64_t id, int64_t byte) {
    (void)id;
    SPDR = (uint8_t)byte;
    while (!(SPSR & (1u << SPIF))) { }
    return (int64_t)SPDR;
}