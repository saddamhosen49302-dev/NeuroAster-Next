#ifndef ASTER_STM_STM32H7CBU6_H
#define ASTER_STM_STM32H7CBU6_H

#include <stdint.h>

#define STM_stm32h7cbu6_PERIPH_BASE (0x400237E0UL)
#define STM_stm32h7cbu6_SYSCLK_MHZ  480

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_stm32h7cbu6_typedef_t;

static inline void stm_stm32h7cbu6_enable(stm_stm32h7cbu6_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_STM32H7CBU6_H */