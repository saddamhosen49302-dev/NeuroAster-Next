#ifndef ASTER_STM_LL_DISCO_B_U585I_H
#define ASTER_STM_LL_DISCO_B_U585I_H

#include <stdint.h>

#define STM_ll_disco_b_u585i_PERIPH_BASE (0x40027940UL)
#define STM_ll_disco_b_u585i_SYSCLK_MHZ  168

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_ll_disco_b_u585i_typedef_t;

static inline void stm_ll_disco_b_u585i_enable(stm_ll_disco_b_u585i_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_LL_DISCO_B_U585I_H */