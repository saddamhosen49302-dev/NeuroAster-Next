#ifndef ASTER_ESP32C2_WIFI_STA_H
#define ASTER_ESP32C2_WIFI_STA_H

#include <stdint.h>

#define ESP_esp32c2_wifi_sta_BASE_ADDR   (0x60000000UL + 0x17D0)
#define ESP_esp32c2_wifi_sta_CPU_MHZ     120

typedef struct {
    volatile uint32_t ctrl_reg;
    volatile uint32_t status_reg;
    volatile uint32_t clk_conf;
    volatile uint32_t int_ena;
} esp_esp32c2_wifi_sta_regs_t;

static inline uint32_t esp_esp32c2_wifi_sta_status(const esp_esp32c2_wifi_sta_regs_t *r) {
    return r ? r->status_reg : 0u;
}

#endif /* ASTER_ESP32C2_WIFI_STA_H */