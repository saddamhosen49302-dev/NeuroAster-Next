#ifndef ASTER_ESP32S2_ULP_FSM_H
#define ASTER_ESP32S2_ULP_FSM_H

#include <stdint.h>

#define ESP_esp32s2_ulp_fsm_BASE_ADDR   (0x3F400000UL + 0x09E0)
#define ESP_esp32s2_ulp_fsm_CPU_MHZ     240

typedef struct {
    volatile uint32_t ctrl_reg;
    volatile uint32_t status_reg;
    volatile uint32_t clk_conf;
    volatile uint32_t int_ena;
} esp_esp32s2_ulp_fsm_regs_t;

static inline uint32_t esp_esp32s2_ulp_fsm_status(const esp_esp32s2_ulp_fsm_regs_t *r) {
    return r ? r->status_reg : 0u;
}

#endif /* ASTER_ESP32S2_ULP_FSM_H */