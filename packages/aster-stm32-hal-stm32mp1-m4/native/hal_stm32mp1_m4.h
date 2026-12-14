#ifndef ASTER_STM_HAL_STM32MP1_M4_H
#define ASTER_STM_HAL_STM32MP1_M4_H

#include <stdint.h>

#define STM_hal_stm32mp1_m4_PERIPH_BASE (0x400279E0UL)
#define STM_hal_stm32mp1_m4_SYSCLK_MHZ  168

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_hal_stm32mp1_m4_typedef_t;

static inline void stm_hal_stm32mp1_m4_enable(stm_hal_stm32mp1_m4_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_HAL_STM32MP1_M4_H */