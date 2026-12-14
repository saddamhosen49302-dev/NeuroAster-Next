#ifndef ASTER_8085_SYS_BUS_A8_A15_H
#define ASTER_8085_SYS_BUS_A8_A15_H

#include <stdint.h>

#define I8085_bus_a8_a15_ADDR ((uint16_t)0x8061)
#define I8085_bus_a8_a15_CLK_HZ 3072000UL

typedef struct {
    uint8_t reg_val;
    uint8_t status_flags;
    uint16_t addr_bus;
} i8085_bus_a8_a15_state_t;

static inline uint8_t i8085_bus_a8_a15_read(const i8085_bus_a8_a15_state_t *st) {
    return st ? st->reg_val : 0u;
}

#endif /* ASTER_8085_SYS_BUS_A8_A15_H */