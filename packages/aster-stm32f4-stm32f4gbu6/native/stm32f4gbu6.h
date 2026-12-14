#ifndef ASTER_STM_STM32F4GBU6_H
#define ASTER_STM_STM32F4GBU6_H

#include <stdint.h>

#define STM_stm32f4gbu6_PERIPH_BASE (0x40021840UL)
#define STM_stm32f4gbu6_SYSCLK_MHZ  180

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_stm32f4gbu6_typedef_t;

static inline void stm_stm32f4gbu6_enable(stm_stm32f4gbu6_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_STM32F4GBU6_H */