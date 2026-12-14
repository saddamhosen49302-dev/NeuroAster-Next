#ifndef ASTER_ESP32H2_XTAL_CLK_H
#define ASTER_ESP32H2_XTAL_CLK_H

#include <stdint.h>

#define ESP_esp32h2_xtal_clk_BASE_ADDR   (0x60000000UL + 0x2960)
#define ESP_esp32h2_xtal_clk_CPU_MHZ     96

typedef struct {
    volatile uint32_t ctrl_reg;
    volatile uint32_t status_reg;
    volatile uint32_t clk_conf;
    volatile uint32_t int_ena;
} esp_esp32h2_xtal_clk_regs_t;

static inline uint32_t esp_esp32h2_xtal_clk_status(const esp_esp32h2_xtal_clk_regs_t *r) {
    return r ? r->status_reg : 0u;
}

#endif /* ASTER_ESP32H2_XTAL_CLK_H */