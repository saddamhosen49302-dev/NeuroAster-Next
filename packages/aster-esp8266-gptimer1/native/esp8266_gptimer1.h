#ifndef ASTER_ESP8266_GPTIMER1_H
#define ASTER_ESP8266_GPTIMER1_H

#include <stdint.h>

#define ESP_esp8266_gptimer1_BASE_ADDR   (0x60000000UL + 0x3370)
#define ESP_esp8266_gptimer1_CPU_MHZ     160

typedef struct {
    volatile uint32_t ctrl_reg;
    volatile uint32_t status_reg;
    volatile uint32_t clk_conf;
    volatile uint32_t int_ena;
} esp_esp8266_gptimer1_regs_t;

static inline uint32_t esp_esp8266_gptimer1_status(const esp_esp8266_gptimer1_regs_t *r) {
    return r ? r->status_reg : 0u;
}

#endif /* ASTER_ESP8266_GPTIMER1_H */