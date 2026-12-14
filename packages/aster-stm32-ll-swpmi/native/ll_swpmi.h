#ifndef ASTER_STM_LL_SWPMI_H
#define ASTER_STM_LL_SWPMI_H

#include <stdint.h>

#define STM_ll_swpmi_PERIPH_BASE (0x40026D40UL)
#define STM_ll_swpmi_SYSCLK_MHZ  168

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_ll_swpmi_typedef_t;

static inline void stm_ll_swpmi_enable(stm_ll_swpmi_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_LL_SWPMI_H */