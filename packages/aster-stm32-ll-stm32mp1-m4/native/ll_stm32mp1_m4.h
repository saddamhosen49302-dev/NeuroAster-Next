#ifndef ASTER_STM_LL_STM32MP1_M4_H
#define ASTER_STM_LL_STM32MP1_M4_H

#include <stdint.h>

#define STM_ll_stm32mp1_m4_PERIPH_BASE (0x40027A00UL)
#define STM_ll_stm32mp1_m4_SYSCLK_MHZ  168

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_ll_stm32mp1_m4_typedef_t;

static inline void stm_ll_stm32mp1_m4_enable(stm_ll_stm32mp1_m4_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_LL_STM32MP1_M4_H */