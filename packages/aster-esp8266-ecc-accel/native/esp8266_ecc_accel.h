#ifndef ASTER_ESP8266_ECC_ACCEL_H
#define ASTER_ESP8266_ECC_ACCEL_H

#include <stdint.h>

#define ESP_esp8266_ecc_accel_BASE_ADDR   (0x60000000UL + 0x3530)
#define ESP_esp8266_ecc_accel_CPU_MHZ     160

typedef struct {
    volatile uint32_t ctrl_reg;
    volatile uint32_t status_reg;
    volatile uint32_t clk_conf;
    volatile uint32_t int_ena;
} esp_esp8266_ecc_accel_regs_t;

static inline uint32_t esp_esp8266_ecc_accel_status(const esp_esp8266_ecc_accel_regs_t *r) {
    return r ? r->status_reg : 0u;
}

#endif /* ASTER_ESP8266_ECC_ACCEL_H */