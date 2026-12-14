#ifndef ASTER_STM_HAL_BLACKPILL_F411CE_H
#define ASTER_STM_HAL_BLACKPILL_F411CE_H

#include <stdint.h>

#define STM_hal_blackpill_f411ce_PERIPH_BASE (0x40027960UL)
#define STM_hal_blackpill_f411ce_SYSCLK_MHZ  168

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_hal_blackpill_f411ce_typedef_t;

static inline void stm_hal_blackpill_f411ce_enable(stm_hal_blackpill_f411ce_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_HAL_BLACKPILL_F411CE_H */