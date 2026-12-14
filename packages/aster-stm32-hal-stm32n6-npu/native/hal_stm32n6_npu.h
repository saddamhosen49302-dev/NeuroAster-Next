#ifndef ASTER_STM_HAL_STM32N6_NPU_H
#define ASTER_STM_HAL_STM32N6_NPU_H

#include <stdint.h>

#define STM_hal_stm32n6_npu_PERIPH_BASE (0x40027A60UL)
#define STM_hal_stm32n6_npu_SYSCLK_MHZ  168

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_hal_stm32n6_npu_typedef_t;

static inline void stm_hal_stm32n6_npu_enable(stm_hal_stm32n6_npu_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_HAL_STM32N6_NPU_H */