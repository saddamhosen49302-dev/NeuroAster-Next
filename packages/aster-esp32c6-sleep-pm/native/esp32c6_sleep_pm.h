#ifndef ASTER_ESP32C6_SLEEP_PM_H
#define ASTER_ESP32C6_SLEEP_PM_H

#include <stdint.h>

#define ESP_esp32c6_sleep_pm_BASE_ADDR   (0x60000000UL + 0x2300)
#define ESP_esp32c6_sleep_pm_CPU_MHZ     160

typedef struct {
    volatile uint32_t ctrl_reg;
    volatile uint32_t status_reg;
    volatile uint32_t clk_conf;
    volatile uint32_t int_ena;
} esp_esp32c6_sleep_pm_regs_t;

static inline uint32_t esp_esp32c6_sleep_pm_status(const esp_esp32c6_sleep_pm_regs_t *r) {
    return r ? r->status_reg : 0u;
}

#endif /* ASTER_ESP32C6_SLEEP_PM_H */