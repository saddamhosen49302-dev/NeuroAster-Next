#ifndef ASTER_STM_STM32G4KBT6_H
#define ASTER_STM_STM32G4KBT6_H

#include <stdint.h>

#define STM_stm32g4kbt6_PERIPH_BASE (0x40022A60UL)
#define STM_stm32g4kbt6_SYSCLK_MHZ  170

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_stm32g4kbt6_typedef_t;

static inline void stm_stm32g4kbt6_enable(stm_stm32g4kbt6_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_STM32G4KBT6_H */