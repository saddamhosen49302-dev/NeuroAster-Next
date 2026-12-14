#ifndef ASTER_STM_HAL_DISCO_H747I_H
#define ASTER_STM_HAL_DISCO_H747I_H

#include <stdint.h>

#define STM_hal_disco_h747i_PERIPH_BASE (0x400278A0UL)
#define STM_hal_disco_h747i_SYSCLK_MHZ  168

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_hal_disco_h747i_typedef_t;

static inline void stm_hal_disco_h747i_enable(stm_hal_disco_h747i_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_HAL_DISCO_H747I_H */