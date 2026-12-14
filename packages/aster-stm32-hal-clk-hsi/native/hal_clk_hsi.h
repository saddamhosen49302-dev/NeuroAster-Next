#ifndef ASTER_STM_HAL_CLK_HSI_H
#define ASTER_STM_HAL_CLK_HSI_H

#include <stdint.h>

#define STM_hal_clk_hsi_PERIPH_BASE (0x40027C60UL)
#define STM_hal_clk_hsi_SYSCLK_MHZ  168

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_hal_clk_hsi_typedef_t;

static inline void stm_hal_clk_hsi_enable(stm_hal_clk_hsi_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_HAL_CLK_HSI_H */