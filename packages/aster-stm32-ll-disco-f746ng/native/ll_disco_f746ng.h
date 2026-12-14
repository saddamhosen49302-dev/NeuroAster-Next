#ifndef ASTER_STM_LL_DISCO_F746NG_H
#define ASTER_STM_LL_DISCO_F746NG_H

#include <stdint.h>

#define STM_ll_disco_f746ng_PERIPH_BASE (0x40027880UL)
#define STM_ll_disco_f746ng_SYSCLK_MHZ  168

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_ll_disco_f746ng_typedef_t;

static inline void stm_ll_disco_f746ng_enable(stm_ll_disco_f746ng_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_LL_DISCO_F746NG_H */