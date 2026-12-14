#ifndef ASTER_ESP32C2_ESP_NN_CONV_H
#define ASTER_ESP32C2_ESP_NN_CONV_H

#include <stdint.h>

#define ESP_esp32c2_esp_nn_conv_BASE_ADDR   (0x60000000UL + 0x18F0)
#define ESP_esp32c2_esp_nn_conv_CPU_MHZ     120

typedef struct {
    volatile uint32_t ctrl_reg;
    volatile uint32_t status_reg;
    volatile uint32_t clk_conf;
    volatile uint32_t int_ena;
} esp_esp32c2_esp_nn_conv_regs_t;

static inline uint32_t esp_esp32c2_esp_nn_conv_status(const esp_esp32c2_esp_nn_conv_regs_t *r) {
    return r ? r->status_reg : 0u;
}

#endif /* ASTER_ESP32C2_ESP_NN_CONV_H */