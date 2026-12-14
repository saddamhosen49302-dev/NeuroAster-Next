#ifndef ASTER_STM_HAL_BLUEPILL_F103C8_H
#define ASTER_STM_HAL_BLUEPILL_F103C8_H

#include <stdint.h>

#define STM_hal_bluepill_f103c8_PERIPH_BASE (0x400279A0UL)
#define STM_hal_bluepill_f103c8_SYSCLK_MHZ  168

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_hal_bluepill_f103c8_typedef_t;

static inline void stm_hal_bluepill_f103c8_enable(stm_hal_bluepill_f103c8_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_HAL_BLUEPILL_F103C8_H */