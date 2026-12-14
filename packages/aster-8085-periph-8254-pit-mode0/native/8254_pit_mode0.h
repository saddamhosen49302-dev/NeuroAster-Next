#ifndef ASTER_8085_PERIPH_8254_PIT_MODE0_H
#define ASTER_8085_PERIPH_8254_PIT_MODE0_H

#include <stdint.h>

#define I8085_8254_pit_mode0_ADDR ((uint16_t)0x803E)
#define I8085_8254_pit_mode0_CLK_HZ 3072000UL

typedef struct {
    uint8_t reg_val;
    uint8_t status_flags;
    uint16_t addr_bus;
} i8085_8254_pit_mode0_state_t;

static inline uint8_t i8085_8254_pit_mode0_read(const i8085_8254_pit_mode0_state_t *st) {
    return st ? st->reg_val : 0u;
}

#endif /* ASTER_8085_PERIPH_8254_PIT_MODE0_H */