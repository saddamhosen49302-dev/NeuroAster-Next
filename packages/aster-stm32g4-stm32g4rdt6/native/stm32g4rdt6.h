#ifndef ASTER_STM_STM32G4RDT6_H
#define ASTER_STM_STM32G4RDT6_H

#include <stdint.h>

#define STM_stm32g4rdt6_PERIPH_BASE (0x400226E0UL)
#define STM_stm32g4rdt6_SYSCLK_MHZ  170

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_stm32g4rdt6_typedef_t;

static inline void stm_stm32g4rdt6_enable(stm_stm32g4rdt6_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_STM32G4RDT6_H */