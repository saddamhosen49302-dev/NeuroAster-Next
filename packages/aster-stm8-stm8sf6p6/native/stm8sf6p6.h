#ifndef ASTER_STM_STM8SF6P6_H
#define ASTER_STM_STM8SF6P6_H

#include <stdint.h>

#define STM_stm8sf6p6_PERIPH_BASE (0x40025700UL)
#define STM_stm8sf6p6_SYSCLK_MHZ  16

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_stm8sf6p6_typedef_t;

static inline void stm_stm8sf6p6_enable(stm_stm8sf6p6_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_STM8SF6P6_H */