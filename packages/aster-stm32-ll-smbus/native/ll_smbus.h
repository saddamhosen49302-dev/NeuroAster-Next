#ifndef ASTER_STM_LL_SMBUS_H
#define ASTER_STM_LL_SMBUS_H

#include <stdint.h>

#define STM_ll_smbus_PERIPH_BASE (0x40026E40UL)
#define STM_ll_smbus_SYSCLK_MHZ  168

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_ll_smbus_typedef_t;

static inline void stm_ll_smbus_enable(stm_ll_smbus_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_LL_SMBUS_H */