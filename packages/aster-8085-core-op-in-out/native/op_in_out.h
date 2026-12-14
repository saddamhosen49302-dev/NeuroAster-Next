#ifndef ASTER_8085_CORE_OP_IN_OUT_H
#define ASTER_8085_CORE_OP_IN_OUT_H

#include <stdint.h>

#define I8085_op_in_out_ADDR ((uint16_t)0x8028)
#define I8085_op_in_out_CLK_HZ 3072000UL

typedef struct {
    uint8_t reg_val;
    uint8_t status_flags;
    uint16_t addr_bus;
} i8085_op_in_out_state_t;

static inline uint8_t i8085_op_in_out_read(const i8085_op_in_out_state_t *st) {
    return st ? st->reg_val : 0u;
}

#endif /* ASTER_8085_CORE_OP_IN_OUT_H */