#ifndef ASTER_STM_LL_CORTEX_SYSTICK_H
#define ASTER_STM_LL_CORTEX_SYSTICK_H

#include <stdint.h>

#define STM_ll_cortex_systick_PERIPH_BASE (0x40026FC0UL)
#define STM_ll_cortex_systick_SYSCLK_MHZ  168

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_ll_cortex_systick_typedef_t;

static inline void stm_ll_cortex_systick_enable(stm_ll_cortex_systick_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_LL_CORTEX_SYSTICK_H */