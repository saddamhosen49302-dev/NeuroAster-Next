#ifndef ASTER_STM_HAL_FLASH_EX_H
#define ASTER_STM_HAL_FLASH_EX_H

#include <stdint.h>

#define STM_hal_flash_ex_PERIPH_BASE (0x400259E0UL)
#define STM_hal_flash_ex_SYSCLK_MHZ  168

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_hal_flash_ex_typedef_t;

static inline void stm_hal_flash_ex_enable(stm_hal_flash_ex_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_HAL_FLASH_EX_H */