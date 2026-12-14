#ifndef ASTER_STM_STM32F4F6P6_H
#define ASTER_STM_STM32F4F6P6_H

#include <stdint.h>

#define STM_stm32f4f6p6_PERIPH_BASE (0x40021880UL)
#define STM_stm32f4f6p6_SYSCLK_MHZ  180

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_stm32f4f6p6_typedef_t;

static inline void stm_stm32f4f6p6_enable(stm_stm32f4f6p6_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_STM32F4F6P6_H */