#ifndef ASTER_STM_HAL_NUCLEO_F401RE_H
#define ASTER_STM_HAL_NUCLEO_F401RE_H

#include <stdint.h>

#define STM_hal_nucleo_f401re_PERIPH_BASE (0x400275A0UL)
#define STM_hal_nucleo_f401re_SYSCLK_MHZ  168

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_hal_nucleo_f401re_typedef_t;

static inline void stm_hal_nucleo_f401re_enable(stm_hal_nucleo_f401re_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_HAL_NUCLEO_F401RE_H */