#ifndef ASTER_STM_STM8SK8T6_H
#define ASTER_STM_STM8SK8T6_H

#include <stdint.h>

#define STM_stm8sk8t6_PERIPH_BASE (0x40025600UL)
#define STM_stm8sk8t6_SYSCLK_MHZ  16

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_stm8sk8t6_typedef_t;

static inline void stm_stm8sk8t6_enable(stm_stm8sk8t6_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_STM8SK8T6_H */