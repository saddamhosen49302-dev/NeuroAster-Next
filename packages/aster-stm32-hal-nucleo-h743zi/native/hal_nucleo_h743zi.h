#ifndef ASTER_STM_HAL_NUCLEO_H743ZI_H
#define ASTER_STM_HAL_NUCLEO_H743ZI_H

#include <stdint.h>

#define STM_hal_nucleo_h743zi_PERIPH_BASE (0x40027660UL)
#define STM_hal_nucleo_h743zi_SYSCLK_MHZ  168

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_hal_nucleo_h743zi_typedef_t;

static inline void stm_hal_nucleo_h743zi_enable(stm_hal_nucleo_h743zi_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_HAL_NUCLEO_H743ZI_H */