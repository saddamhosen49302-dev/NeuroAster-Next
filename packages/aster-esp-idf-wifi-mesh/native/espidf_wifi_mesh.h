#ifndef ASTER_ESPIDF_WIFI_MESH_H
#define ASTER_ESPIDF_WIFI_MESH_H

#include <stdint.h>

#define ESP_espidf_wifi_mesh_BASE_ADDR   (0x3FF00000UL + 0x3D70)
#define ESP_espidf_wifi_mesh_CPU_MHZ     240

typedef struct {
    volatile uint32_t ctrl_reg;
    volatile uint32_t status_reg;
    volatile uint32_t clk_conf;
    volatile uint32_t int_ena;
} esp_espidf_wifi_mesh_regs_t;

static inline uint32_t esp_espidf_wifi_mesh_status(const esp_espidf_wifi_mesh_regs_t *r) {
    return r ? r->status_reg : 0u;
}

#endif /* ASTER_ESPIDF_WIFI_MESH_H */