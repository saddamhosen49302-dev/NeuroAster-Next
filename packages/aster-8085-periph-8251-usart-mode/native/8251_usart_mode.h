#ifndef ASTER_8085_PERIPH_8251_USART_MODE_H
#define ASTER_8085_PERIPH_8251_USART_MODE_H

#include <stdint.h>

#define I8085_8251_usart_mode_ADDR ((uint16_t)0x804E)
#define I8085_8251_usart_mode_CLK_HZ 3072000UL

typedef struct {
    uint8_t reg_val;
    uint8_t status_flags;
    uint16_t addr_bus;
} i8085_8251_usart_mode_state_t;

static inline uint8_t i8085_8251_usart_mode_read(const i8085_8251_usart_mode_state_t *st) {
    return st ? st->reg_val : 0u;
}

#endif /* ASTER_8085_PERIPH_8251_USART_MODE_H */