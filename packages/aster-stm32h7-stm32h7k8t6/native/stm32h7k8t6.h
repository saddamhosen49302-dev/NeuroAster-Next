#ifndef ASTER_STM_STM32H7K8T6_H
#define ASTER_STM_STM32H7K8T6_H

#include <stdint.h>

#define STM_stm32h7k8t6_PERIPH_BASE (0x400236C0UL)
#define STM_stm32h7k8t6_SYSCLK_MHZ  480

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_stm32h7k8t6_typedef_t;

static inline void stm_stm32h7k8t6_enable(stm_stm32h7k8t6_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_STM32H7K8T6_H */