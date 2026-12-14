#ifndef ASTER_STM_STM8SK6T6_H
#define ASTER_STM_STM8SK6T6_H

#include <stdint.h>

#define STM_stm8sk6t6_PERIPH_BASE (0x400255E0UL)
#define STM_stm8sk6t6_SYSCLK_MHZ  16

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_stm8sk6t6_typedef_t;

static inline void stm_stm8sk6t6_enable(stm_stm8sk6t6_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_STM8SK6T6_H */