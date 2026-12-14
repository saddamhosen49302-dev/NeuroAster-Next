#ifndef ASTER_ESP32P4_ULP_RISCV_H
#define ASTER_ESP32P4_ULP_RISCV_H

#include <stdint.h>

#define ESP_esp32p4_ulp_riscv_BASE_ADDR   (0x50000000UL + 0x2F70)
#define ESP_esp32p4_ulp_riscv_CPU_MHZ     400

typedef struct {
    volatile uint32_t ctrl_reg;
    volatile uint32_t status_reg;
    volatile uint32_t clk_conf;
    volatile uint32_t int_ena;
} esp_esp32p4_ulp_riscv_regs_t;

static inline uint32_t esp_esp32p4_ulp_riscv_status(const esp_esp32p4_ulp_riscv_regs_t *r) {
    return r ? r->status_reg : 0u;
}

#endif /* ASTER_ESP32P4_ULP_RISCV_H */