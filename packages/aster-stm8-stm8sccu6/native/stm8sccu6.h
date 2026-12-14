#ifndef ASTER_STM_STM8SCCU6_H
#define ASTER_STM_STM8SCCU6_H

#include <stdint.h>

#define STM_stm8sccu6_PERIPH_BASE (0x40025740UL)
#define STM_stm8sccu6_SYSCLK_MHZ  16

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_stm8sccu6_typedef_t;

static inline void stm_stm8sccu6_enable(stm_stm8sccu6_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_STM8SCCU6_H */