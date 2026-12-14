#ifndef ASTER_ESP32P4_WIFI_STA_H
#define ASTER_ESP32P4_WIFI_STA_H

#include <stdint.h>

#define ESP_esp32p4_wifi_sta_BASE_ADDR   (0x50000000UL + 0x30D0)
#define ESP_esp32p4_wifi_sta_CPU_MHZ     400

typedef struct {
    volatile uint32_t ctrl_reg;
    volatile uint32_t status_reg;
    volatile uint32_t clk_conf;
    volatile uint32_t int_ena;
} esp_esp32p4_wifi_sta_regs_t;

static inline uint32_t esp_esp32p4_wifi_sta_status(const esp_esp32p4_wifi_sta_regs_t *r) {
    return r ? r->status_reg : 0u;
}

#endif /* ASTER_ESP32P4_WIFI_STA_H */