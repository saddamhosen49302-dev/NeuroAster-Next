#ifndef ASTER_ESP32_LITTLEFS_H
#define ASTER_ESP32_LITTLEFS_H

#include <stdint.h>

#define ESP_esp32_littlefs_BASE_ADDR   (0x3FF40000UL + 0x04C0)
#define ESP_esp32_littlefs_CPU_MHZ     240

typedef struct {
    volatile uint32_t ctrl_reg;
    volatile uint32_t status_reg;
    volatile uint32_t clk_conf;
    volatile uint32_t int_ena;
} esp_esp32_littlefs_regs_t;

static inline uint32_t esp_esp32_littlefs_status(const esp_esp32_littlefs_regs_t *r) {
    return r ? r->status_reg : 0u;
}

#endif /* ASTER_ESP32_LITTLEFS_H */