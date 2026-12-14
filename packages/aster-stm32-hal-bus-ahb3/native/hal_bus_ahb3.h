#ifndef ASTER_STM_HAL_BUS_AHB3_H
#define ASTER_STM_HAL_BUS_AHB3_H

#include <stdint.h>

#define STM_hal_bus_ahb3_PERIPH_BASE (0x40027B20UL)
#define STM_hal_bus_ahb3_SYSCLK_MHZ  168

typedef struct {
    volatile uint32_t cr;
    volatile uint32_t sr;
    volatile uint32_t dr;
    volatile uint32_t ccr;
} stm_hal_bus_ahb3_typedef_t;

static inline void stm_hal_bus_ahb3_enable(stm_hal_bus_ahb3_typedef_t *periph) {
    if (periph) { periph->cr |= 0x1u; }
}

#endif /* ASTER_STM_HAL_BUS_AHB3_H */