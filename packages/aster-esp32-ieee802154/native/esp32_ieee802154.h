#ifndef ASTER_ESP32_IEEE802154_H
#define ASTER_ESP32_IEEE802154_H

#include <stdint.h>

#define ESP_esp32_ieee802154_BASE_ADDR   (0x3FF40000UL + 0x05B0)
#define ESP_esp32_ieee802154_CPU_MHZ     240

typedef struct {
    volatile uint32_t ctrl_reg;
    volatile uint32_t status_reg;
    volatile uint32_t clk_conf;
    volatile uint32_t int_ena;
} esp_esp32_ieee802154_regs_t;

static inline uint32_t esp_esp32_ieee802154_status(const esp_esp32_ieee802154_regs_t *r) {
    return r ? r->status_reg : 0u;
}

#endif /* ASTER_ESP32_IEEE802154_H */