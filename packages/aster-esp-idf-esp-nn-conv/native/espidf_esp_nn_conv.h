#ifndef ASTER_ESPIDF_ESP_NN_CONV_H
#define ASTER_ESPIDF_ESP_NN_CONV_H

#include <stdint.h>

#define ESP_espidf_esp_nn_conv_BASE_ADDR   (0x3FF00000UL + 0x3E70)
#define ESP_espidf_esp_nn_conv_CPU_MHZ     240

typedef struct {
    volatile uint32_t ctrl_reg;
    volatile uint32_t status_reg;
    volatile uint32_t clk_conf;
    volatile uint32_t int_ena;
} esp_espidf_esp_nn_conv_regs_t;

static inline uint32_t esp_espidf_esp_nn_conv_status(const esp_espidf_esp_nn_conv_regs_t *r) {
    return r ? r->status_reg : 0u;
}

#endif /* ASTER_ESPIDF_ESP_NN_CONV_H */