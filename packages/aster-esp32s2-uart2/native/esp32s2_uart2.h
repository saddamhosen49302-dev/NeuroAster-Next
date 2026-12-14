#ifndef ASTER_ESP32S2_UART2_H
#define ASTER_ESP32S2_UART2_H

#include <stdint.h>

#define ESP_esp32s2_uart2_BASE_ADDR   (0x3F400000UL + 0x06A0)
#define ESP_esp32s2_uart2_CPU_MHZ     240

typedef struct {
    volatile uint32_t ctrl_reg;
    volatile uint32_t status_reg;
    volatile uint32_t clk_conf;
    volatile uint32_t int_ena;
} esp_esp32s2_uart2_regs_t;

static inline uint32_t esp_esp32s2_uart2_status(const esp_esp32s2_uart2_regs_t *r) {
    return r ? r->status_reg : 0u;
}

#endif /* ASTER_ESP32S2_UART2_H */