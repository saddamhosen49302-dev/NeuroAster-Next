#ifndef ASTER_ESP32_AES_ACCEL_H
#define ASTER_ESP32_AES_ACCEL_H

#include <stdint.h>

#define ESP_esp32_aes_accel_BASE_ADDR   (0x3FF40000UL + 0x0300)
#define ESP_esp32_aes_accel_CPU_MHZ     240

typedef struct {
    volatile uint32_t ctrl_reg;
    volatile uint32_t status_reg;
    volatile uint32_t clk_conf;
    volatile uint32_t int_ena;
} esp_esp32_aes_accel_regs_t;

static inline uint32_t esp_esp32_aes_accel_status(const esp_esp32_aes_accel_regs_t *r) {
    return r ? r->status_reg : 0u;
}

#endif /* ASTER_ESP32_AES_ACCEL_H */