#ifndef ASTER_STM_HAL_TSC_H
#define ASTER_STM_HAL_TSC_H

#include <stdint.h>

#define STM_hal_tsc_PERIPH_BASE (0x40026CE0UL)
#define STM_hal_tsc_SYSCLK_MHZ  168

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_hal_tsc_typedef_t;

static inline void stm_hal_tsc_enable(stm_hal_tsc_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_HAL_TSC_H */