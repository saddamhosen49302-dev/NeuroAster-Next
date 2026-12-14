#ifndef ASTER_ESP8266_PCNT_H
#define ASTER_ESP8266_PCNT_H

#include <stdint.h>

#define ESP_esp8266_pcnt_BASE_ADDR   (0x60000000UL + 0x3350)
#define ESP_esp8266_pcnt_CPU_MHZ     160

typedef struct {
    volatile uint32_t ctrl_reg;
    volatile uint32_t status_reg;
    volatile uint32_t clk_conf;
    volatile uint32_t int_ena;
} esp_esp8266_pcnt_regs_t;

static inline uint32_t esp_esp8266_pcnt_status(const esp_esp8266_pcnt_regs_t *r) {
    return r ? r->status_reg : 0u;
}

#endif /* ASTER_ESP8266_PCNT_H */