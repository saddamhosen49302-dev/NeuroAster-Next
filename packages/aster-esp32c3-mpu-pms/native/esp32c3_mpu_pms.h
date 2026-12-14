#ifndef ASTER_ESP32C3_MPU_PMS_H
#define ASTER_ESP32C3_MPU_PMS_H

#include <stdint.h>

#define ESP_esp32c3_mpu_pms_BASE_ADDR   (0x60000000UL + 0x1D20)
#define ESP_esp32c3_mpu_pms_CPU_MHZ     160

typedef struct {
    volatile uint32_t ctrl_reg;
    volatile uint32_t status_reg;
    volatile uint32_t clk_conf;
    volatile uint32_t int_ena;
} esp_esp32c3_mpu_pms_regs_t;

static inline uint32_t esp_esp32c3_mpu_pms_status(const esp_esp32c3_mpu_pms_regs_t *r) {
    return r ? r->status_reg : 0u;
}

#endif /* ASTER_ESP32C3_MPU_PMS_H */