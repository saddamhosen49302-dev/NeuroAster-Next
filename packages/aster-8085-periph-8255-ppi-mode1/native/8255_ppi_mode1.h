#ifndef ASTER_8085_PERIPH_8255_PPI_MODE1_H
#define ASTER_8085_PERIPH_8255_PPI_MODE1_H

#include <stdint.h>

#define I8085_8255_ppi_mode1_ADDR ((uint16_t)0x8034)
#define I8085_8255_ppi_mode1_CLK_HZ 3072000UL

typedef struct {
    uint8_t reg_val;
    uint8_t status_flags;
    uint16_t addr_bus;
} i8085_8255_ppi_mode1_state_t;

static inline uint8_t i8085_8255_ppi_mode1_read(const i8085_8255_ppi_mode1_state_t *st) {
    return st ? st->reg_val : 0u;
}

#endif /* ASTER_8085_PERIPH_8255_PPI_MODE1_H */