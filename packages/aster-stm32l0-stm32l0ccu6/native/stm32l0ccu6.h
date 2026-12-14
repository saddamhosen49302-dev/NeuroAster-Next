#ifndef ASTER_STM_STM32L0CCU6_H
#define ASTER_STM_STM32L0CCU6_H

#include <stdint.h>

#define STM_stm32l0ccu6_PERIPH_BASE (0x40023E40UL)
#define STM_stm32l0ccu6_SYSCLK_MHZ  32

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_stm32l0ccu6_typedef_t;

static inline void stm_stm32l0ccu6_enable(stm_stm32l0ccu6_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_STM32L0CCU6_H */