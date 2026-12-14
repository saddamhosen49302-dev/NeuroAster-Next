#ifndef ASTER_STM_LL_FREERTOS_CMSIS_H
#define ASTER_STM_LL_FREERTOS_CMSIS_H

#include <stdint.h>

#define STM_ll_freertos_cmsis_PERIPH_BASE (0x40027400UL)
#define STM_ll_freertos_cmsis_SYSCLK_MHZ  168

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_ll_freertos_cmsis_typedef_t;

static inline void stm_ll_freertos_cmsis_enable(stm_ll_freertos_cmsis_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_LL_FREERTOS_CMSIS_H */