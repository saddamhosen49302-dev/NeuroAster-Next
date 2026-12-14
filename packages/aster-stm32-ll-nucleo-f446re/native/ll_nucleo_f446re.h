#ifndef ASTER_STM_LL_NUCLEO_F446RE_H
#define ASTER_STM_LL_NUCLEO_F446RE_H

#include <stdint.h>

#define STM_ll_nucleo_f446re_PERIPH_BASE (0x40027600UL)
#define STM_ll_nucleo_f446re_SYSCLK_MHZ  168

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_ll_nucleo_f446re_typedef_t;

static inline void stm_ll_nucleo_f446re_enable(stm_ll_nucleo_f446re_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_LL_NUCLEO_F446RE_H */