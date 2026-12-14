#ifndef ASTER_8085_SYS_BUS_AD0_AD7_H
#define ASTER_8085_SYS_BUS_AD0_AD7_H

#include <stdint.h>

#define I8085_bus_ad0_ad7_ADDR ((uint16_t)0x8060)
#define I8085_bus_ad0_ad7_CLK_HZ 3072000UL

typedef struct {
    uint8_t reg_val;
    uint8_t status_flags;
    uint16_t addr_bus;
} i8085_bus_ad0_ad7_state_t;

static inline uint8_t i8085_bus_ad0_ad7_read(const i8085_bus_ad0_ad7_state_t *st) {
    return st ? st->reg_val : 0u;
}

#endif /* ASTER_8085_SYS_BUS_AD0_AD7_H */