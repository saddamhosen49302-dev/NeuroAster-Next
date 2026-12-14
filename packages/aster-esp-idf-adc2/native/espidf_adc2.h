#ifndef ASTER_ESPIDF_ADC2_H
#define ASTER_ESPIDF_ADC2_H

#include <stdint.h>

#define ESP_espidf_adc2_BASE_ADDR   (0x3FF00000UL + 0x3A00)
#define ESP_espidf_adc2_CPU_MHZ     240

typedef struct {
    volatile uint32_t ctrl_reg;
    volatile uint32_t status_reg;
    volatile uint32_t clk_conf;
    volatile uint32_t int_ena;
} esp_espidf_adc2_regs_t;

static inline uint32_t esp_espidf_adc2_status(const esp_espidf_adc2_regs_t *r) {
    return r ? r->status_reg : 0u;
}

#endif /* ASTER_ESPIDF_ADC2_H */