#ifndef ASTER_ESP32C3_RTC_CNTL_H
#define ASTER_ESP32C3_RTC_CNTL_H

#include <stdint.h>

#define ESP_esp32c3_rtc_cntl_BASE_ADDR   (0x60000000UL + 0x1C90)
#define ESP_esp32c3_rtc_cntl_CPU_MHZ     160

typedef struct {
    volatile uint32_t ctrl_reg;
    volatile uint32_t status_reg;
    volatile uint32_t clk_conf;
    volatile uint32_t int_ena;
} esp_esp32c3_rtc_cntl_regs_t;

static inline uint32_t esp_esp32c3_rtc_cntl_status(const esp_esp32c3_rtc_cntl_regs_t *r) {
    return r ? r->status_reg : 0u;
}

#endif /* ASTER_ESP32C3_RTC_CNTL_H */