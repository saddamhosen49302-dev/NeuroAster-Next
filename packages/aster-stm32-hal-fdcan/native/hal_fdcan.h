#ifndef ASTER_STM_HAL_FDCAN_H
#define ASTER_STM_HAL_FDCAN_H

#include <stdint.h>

#define STM_hal_fdcan_PERIPH_BASE (0x400262A0UL)
#define STM_hal_fdcan_SYSCLK_MHZ  168

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_hal_fdcan_typedef_t;

static inline void stm_hal_fdcan_enable(stm_hal_fdcan_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_HAL_FDCAN_H */