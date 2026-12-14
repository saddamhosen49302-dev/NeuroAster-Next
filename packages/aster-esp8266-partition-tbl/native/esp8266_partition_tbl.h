#ifndef ASTER_ESP8266_PARTITION_TBL_H
#define ASTER_ESP8266_PARTITION_TBL_H

#include <stdint.h>

#define ESP_esp8266_partition_tbl_BASE_ADDR   (0x60000000UL + 0x3700)
#define ESP_esp8266_partition_tbl_CPU_MHZ     160

typedef struct {
    volatile uint32_t ctrl_reg;
    volatile uint32_t status_reg;
    volatile uint32_t clk_conf;
    volatile uint32_t int_ena;
} esp_esp8266_partition_tbl_regs_t;

static inline uint32_t esp_esp8266_partition_tbl_status(const esp_esp8266_partition_tbl_regs_t *r) {
    return r ? r->status_reg : 0u;
}

#endif /* ASTER_ESP8266_PARTITION_TBL_H */