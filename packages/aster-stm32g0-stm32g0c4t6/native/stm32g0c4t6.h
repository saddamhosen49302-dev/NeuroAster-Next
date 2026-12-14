#ifndef ASTER_STM_STM32G0C4T6_H
#define ASTER_STM_STM32G0C4T6_H

#include <stdint.h>

#define STM_stm32g0c4t6_PERIPH_BASE (0x40021F60UL)
#define STM_stm32g0c4t6_SYSCLK_MHZ  64

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_stm32g0c4t6_typedef_t;

static inline void stm_stm32g0c4t6_enable(stm_stm32g0c4t6_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_STM32G0C4T6_H */