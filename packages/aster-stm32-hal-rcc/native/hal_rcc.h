#ifndef ASTER_STM_HAL_RCC_H
#define ASTER_STM_HAL_RCC_H

#include <stdint.h>

#define STM_hal_rcc_PERIPH_BASE (0x400257A0UL)
#define STM_hal_rcc_SYSCLK_MHZ  168

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_hal_rcc_typedef_t;

static inline void stm_hal_rcc_enable(stm_hal_rcc_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_HAL_RCC_H */